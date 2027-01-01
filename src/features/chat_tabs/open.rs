use std::ffi::OsString;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::host::TabHost;
use super::report::{TAB_VARIABLE, needs_answer};
use super::sessions::list_all_sessions;
use super::tab::{ChatStart, TabKind};
use crate::chats::{Chat, find_leaf};
use crate::features::chat_wrap::session::{build_wrapped_command, is_wrappable_program};
use crate::features::chat_wrap::theme::match_theme;
use crate::features::picker::Outcome;
use crate::features::tab_status::hook::TabState;
use crate::features::tab_status::write_chat_tab_hooks;
use crate::launch::{ChatCommand, find_claude, prepare_chat};
use crate::log::log_event;
use crate::profiles::find_config_env;
use crate::profiles::shared_setup::find_plugins_env;
use crate::settings::{Settings, TabStatus};
use crate::skin::Skin;
use crate::term::{Caps, ColorMode};

pub fn find_missing_part(is_chat_skin_on: bool) -> Option<&'static str> {
    if !is_chat_skin_on {
        return Some("turn on Show the skin in chats first");
    }
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let claude = find_claude(&search_path, cfg!(windows), &|path| path.is_file())?;
    (!is_wrappable_program(&claude)).then_some("needs Claude's own installer, not the npm one")
}

pub fn can_run_tabs(settings: &Settings, caps: &Caps) -> bool {
    settings.new_view
        && caps.colors == ColorMode::TrueColor
        && find_missing_part(settings.chat_skin).is_none()
}

fn remove_session_variables(command: &mut CommandBuilder) {
    let names = [
        "CLAUDECODE",
        "AI_AGENT",
        "CLAUDE_CODE_BRIDGE_SESSION_ID",
        "CLAUDE_CODE_CHILD_NOTES_DIR",
        "CLAUDE_CODE_CHILD_SESSION",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CODE_EXECPATH",
        "CLAUDE_CODE_MESSAGING_SOCKET",
        "CLAUDE_CODE_MESSAGING_TOKEN",
        "CLAUDE_CODE_SESSION_ATTENDED",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_PID",
        "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN",
    ];
    for name in names {
        command.env_remove(name);
    }
}

pub fn build_tab_command(chat: &ChatCommand) -> CommandBuilder {
    let mut command = build_wrapped_command(&chat.claude, &chat.args, Path::new(&chat.dir), true);
    remove_session_variables(&mut command);
    command.env("CLAUDE_CODE_NO_FLICKER", "1");
    command.env(TAB_VARIABLE, "1");
    command
}

fn use_account(command: &mut CommandBuilder, account_dir: &Path) {
    match find_config_env(account_dir) {
        Some(dir) => command.env("CLAUDE_CONFIG_DIR", dir),
        None => command.env_remove("CLAUDE_CONFIG_DIR"),
    }
    if let Some(plugins) = find_plugins_env(account_dir) {
        command.env("CLAUDE_CODE_PLUGIN_CACHE_DIR", plugins);
    }
}

fn pick_folder(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Resume { dir, .. } | Outcome::Attach { dir, .. } => Some(dir.clone()),
        _ => None,
    }
}

fn describe_start(outcome: &Outcome, chat: Option<&Chat>, folder: &str) -> ChatStart {
    let title = match (outcome, chat) {
        (_, Some(chat)) => chat.title.clone(),
        (
            Outcome::NewChat { dir }
            | Outcome::Resume { dir, .. }
            | Outcome::Worktree { dir }
            | Outcome::Attach { dir, .. }
            | Outcome::Fork { dir, .. },
            None,
        ) => find_leaf(dir),
        _ => "CCL Skin Creation".to_string(),
    };
    let chat_id = match outcome {
        Outcome::Resume { id, .. } | Outcome::Attach { id, .. } => Some(id.clone()),
        _ => None,
    };
    ChatStart {
        title,
        is_resumed: chat_id.is_some(),
        chat_id,
        folder: folder.to_string(),
        kind: TabKind::Own,
        background_id: None,
    }
}

pub(super) fn is_same_folder(left: &Path, right: &Path) -> bool {
    let normal = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    normal(left) == normal(right)
}

pub(super) fn list_chat_ids(chat: &Chat) -> Vec<&String> {
    std::iter::once(&chat.id)
        .chain(&chat.previous_ids)
        .chain(&chat.continued_in)
        .collect()
}

pub(super) fn pick_resumed_part(outcome: &Outcome, chat: &Chat) -> Option<Outcome> {
    let Outcome::Resume { dir, .. } = outcome else {
        return None;
    };
    Some(Outcome::Resume {
        dir: dir.clone(),
        id: chat.find_id_with_messages().to_string(),
    })
}

fn find_picked_chat<'c>(outcome: &Outcome, chats: &'c [Chat]) -> Option<&'c Chat> {
    match outcome {
        Outcome::Resume { id, .. } => chats.iter().find(|chat| &chat.id == id),
        Outcome::Attach { id, .. } => chats.iter().find(|chat| list_chat_ids(chat).contains(&id)),
        _ => None,
    }
}

impl TabHost {
    pub fn follow_settings(&mut self, settings: &Settings, caps: &Caps, skin: &Skin) {
        self.companion = (settings.new_view && settings.companion).then(|| skin.companion.clone());
        self.has_alerts = settings.chat_alerts;
        self.has_window_titles = settings.tab_status != TabStatus::Off;
        self.is_on = can_run_tabs(settings, caps) || !self.tabs.is_empty();
    }

    pub(super) fn find_attach_id(&self, chat: &Chat) -> Option<String> {
        let sessions = list_all_sessions(&self.list_account_dirs());
        self.lookup.remember(sessions);
        self.find_known_attach_id(chat)
    }

    fn find_known_attach_id(&self, chat: &Chat) -> Option<String> {
        self.lookup
            .find_background(&list_chat_ids(chat))?
            .background_id
    }

    pub fn find_busy_chat_in(&self, folder: &Path) -> Option<String> {
        let is_same = |other: &str| is_same_folder(Path::new(other), folder);
        let busy_tab = self.tabs.iter().find(|tab| {
            let state = tab.live().state.clone();
            tab.exit.is_none()
                && is_same(&tab.start.folder)
                && (state == TabState::Working || needs_answer(&state))
        });
        if let Some(tab) = busy_tab {
            return Some(tab.find_name());
        }
        let sessions = list_all_sessions(&self.list_account_dirs())?;
        sessions
            .into_iter()
            .find(|session| {
                session.read_state() == TabState::Working
                    && session.folder.as_deref().is_some_and(is_same)
            })
            .map(|session| session.name.unwrap_or_else(|| "Another chat".to_string()))
    }

    pub fn open_chat(&mut self, outcome: &Outcome, chats: &[Chat]) -> Result<u64, String> {
        let is_known = find_picked_chat(outcome, chats).is_some();
        let has_fresh_list = is_known && self.has_unnamed_chat();
        if has_fresh_list {
            self.learn_from_sessions_now();
        }
        self.open_with_list(outcome, chats, has_fresh_list)
    }

    pub(super) fn open_with_list(
        &mut self,
        outcome: &Outcome,
        chats: &[Chat],
        has_fresh_list: bool,
    ) -> Result<u64, String> {
        let chat = find_picked_chat(outcome, chats);
        if let Some(id) = chat.and_then(|chat| self.find_tab_of(chat)) {
            self.select(id);
            return Ok(id);
        }
        let background_id = match outcome {
            Outcome::Attach { background_id, .. } => Some(background_id.clone()),
            _ if has_fresh_list => chat.and_then(|chat| self.find_known_attach_id(chat)),
            _ => chat.and_then(|chat| self.find_attach_id(chat)),
        };
        let resumed = chat
            .filter(|_| background_id.is_none())
            .and_then(|chat| pick_resumed_part(outcome, chat));
        let outcome = resumed.as_ref().unwrap_or(outcome);
        let hooks = write_chat_tab_hooks(&self.launcher_dir).ok();
        let attached = background_id.clone().zip(pick_folder(outcome));
        let attached = attached.map(|(background_id, dir)| Outcome::Attach {
            dir,
            id: String::new(),
            background_id,
        });
        let prepared = attached.as_ref().unwrap_or(outcome);
        let mut command = prepare_chat(prepared, Some(&self.launcher_dir), hooks.as_deref())
            .ok_or_else(|| "nothing to open".to_string())?
            .map_err(|problem| problem.message)?;
        let mut start = describe_start(outcome, chat, &command.dir);
        let account_dir = background_id
            .as_deref()
            .and_then(|short_id| self.lookup.find_account_of(short_id))
            .unwrap_or_else(|| self.find_account_dir().to_path_buf());
        if let Some(short_id) = background_id {
            command.args = vec![OsString::from("attach"), OsString::from(&short_id)];
            start.kind = TabKind::Attached;
            start.background_id = Some(short_id);
        }
        command.args = match_theme(command.args, self.look.base, &self.launcher_dir);
        let kind = match start.kind {
            TabKind::Own => "own",
            TabKind::Attached => "attached",
        };
        let mut tab_command = build_tab_command(&command);
        if account_dir != self.find_account_dir() {
            use_account(&mut tab_command, &account_dir);
        }
        let id = self.open(start, tab_command)?;
        if let Some(tab) = self.find_mut(id) {
            tab.claude_dir = account_dir;
        }
        log_event(
            &self.launcher_dir,
            &format!("tab_open kind={kind} open={}", self.count_open()),
        );
        Ok(id)
    }
}
