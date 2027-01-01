use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::account::claude_cli::ask_claude_within;
use crate::features::tab_status::hook::TabState;
use crate::profiles::find_config_env;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaudeSession {
    pub session_id: String,
    pub process_id: Option<u32>,
    pub background_id: Option<String>,
    pub status: String,
    pub folder: Option<String>,
    pub name: Option<String>,
    pub account_dir: PathBuf,
}

impl ClaudeSession {
    fn is_in_background(&self) -> bool {
        self.background_id.is_some() && self.status != "stopped"
    }

    pub fn read_state(&self) -> TabState {
        match self.status.as_str() {
            "busy" | "working" | "running" => TabState::Working,
            "waiting" | "blocked" => TabState::Question,
            "failed" => TabState::Failed,
            "idle" | "done" => TabState::YourTurn,
            _ => TabState::Quiet,
        }
    }
}

pub fn parse_sessions(json: &[u8]) -> Option<Vec<ClaudeSession>> {
    let sessions: Vec<Value> = serde_json::from_slice(json).ok()?;
    let read_text = |session: &Value, key: &str| session[key].as_str().map(str::to_string);
    Some(
        sessions
            .iter()
            .filter_map(|session| {
                Some(ClaudeSession {
                    session_id: read_text(session, "sessionId")?,
                    process_id: session["pid"]
                        .as_u64()
                        .and_then(|pid| u32::try_from(pid).ok()),
                    background_id: read_text(session, "id"),
                    status: read_text(session, "state")
                        .or_else(|| read_text(session, "status"))
                        .unwrap_or_default(),
                    folder: read_text(session, "cwd"),
                    name: read_text(session, "name"),
                    account_dir: PathBuf::new(),
                })
            })
            .collect(),
    )
}

pub fn list_sessions(account_dir: &Path) -> Option<Vec<ClaudeSession>> {
    let output = ask_account(account_dir, &["agents", "--json", "--all"])?;
    output.status.success().then_some(())?;
    let mut sessions = parse_sessions(&output.stdout)?;
    for session in &mut sessions {
        session.account_dir = account_dir.to_path_buf();
    }
    Some(sessions)
}

fn ask_account(account_dir: &Path, args: &[&str]) -> Option<Output> {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let limit = Duration::from_secs(15);
    ask_claude_within(limit, find_config_env(account_dir), &search_path, args)
}

pub fn list_all_sessions(account_dirs: &[PathBuf]) -> Option<Vec<ClaudeSession>> {
    let answers: Vec<_> = thread::scope(|scope| {
        let asked: Vec<_> = account_dirs
            .iter()
            .map(|dir| scope.spawn(|| list_sessions(dir)))
            .collect();
        asked
            .into_iter()
            .map(|answer| answer.join().ok().flatten())
            .collect()
    });
    let has_answer = answers.iter().any(Option::is_some);
    has_answer.then(|| answers.into_iter().flatten().flatten().collect())
}

pub fn stop_background_chat(account_dir: &Path, background_id: &str) -> bool {
    ask_account(account_dir, &["stop", background_id]).is_some_and(|output| output.status.success())
}

#[derive(Clone, Default)]
pub struct SessionLookup {
    known: Arc<Mutex<Option<Vec<ClaudeSession>>>>,
    has_news: Arc<AtomicBool>,
}

impl SessionLookup {
    pub fn refresh(&self, account_dirs: Vec<PathBuf>) {
        let (known, has_news) = (self.known.clone(), self.has_news.clone());
        thread::spawn(move || {
            let sessions = list_all_sessions(&account_dirs);
            if let Ok(mut slot) = known.lock() {
                *slot = sessions;
                has_news.store(true, Ordering::SeqCst);
            }
        });
    }

    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::SeqCst)
    }

    pub fn remember(&self, sessions: Option<Vec<ClaudeSession>>) {
        if let Ok(mut slot) = self.known.lock() {
            *slot = sessions;
        }
    }

    fn find(&self, is_wanted: impl Fn(&ClaudeSession) -> bool) -> Option<ClaudeSession> {
        let known = self.known.lock().ok()?;
        known
            .as_ref()?
            .iter()
            .find(|session| is_wanted(session))
            .cloned()
    }

    pub fn find_by_process(&self, process_id: u32) -> Option<ClaudeSession> {
        self.find(|session| session.process_id == Some(process_id))
    }

    pub fn list_background_chats(&self) -> Vec<String> {
        let Ok(known) = self.known.lock() else {
            return Vec::new();
        };
        known
            .iter()
            .flatten()
            .filter(|session| session.is_in_background())
            .map(|session| session.session_id.clone())
            .collect()
    }

    pub fn has_answer(&self) -> bool {
        self.known.lock().is_ok_and(|known| known.is_some())
    }

    pub fn may_be_in_background(&self, chat_ids: &[&String]) -> bool {
        !self.has_answer() || self.find_background(chat_ids).is_some()
    }

    pub fn is_in_other_window(&self, chat_ids: &[&String]) -> bool {
        let is_there = |session: &ClaudeSession| {
            session.background_id.is_none()
                && session.process_id.is_some()
                && chat_ids.contains(&&session.session_id)
        };
        self.find(is_there).is_some()
    }

    pub fn find_account_of(&self, background_id: &str) -> Option<PathBuf> {
        let session = self.find(|session| session.background_id.as_deref() == Some(background_id));
        session.map(|session| session.account_dir)
    }

    pub fn find_background(&self, chat_ids: &[&String]) -> Option<ClaudeSession> {
        self.find(|session| session.is_in_background() && chat_ids.contains(&&session.session_id))
    }
}
