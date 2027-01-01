use std::cell::Cell;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use jiff::{Timestamp, Zoned};

use self::sign_in::parse_sign_in;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use self::claude_cli::ask_claude;
use self::claude_version::{is_outdated, parse_claude_version, remember_version};
use self::limits::{UsageLimits, parse_usage_text};
use self::login_end::{parse_login_end, take_login_warning};
use crate::log::log_event;

pub mod claude_cli;
pub mod claude_version;
pub mod limits;
pub mod login_end;
pub mod sign_in;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountNews {
    Outdated(String),
    LoggedOut,
    Limits(UsageLimits),
    Unchanged,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct UsageCache {
    checked_ms: i64,
    limits: UsageLimits,
    unusable_version: String,
}

fn find_cache_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("cache").join("usage-limits.json")
}

fn read_cache(launcher_dir: &Path) -> UsageCache {
    fs::read(find_cache_file(launcher_dir))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn read_known_limits(launcher_dir: &Path) -> UsageLimits {
    read_cache(launcher_dir)
        .limits
        .drop_finished(Timestamp::now().as_millisecond())
}

fn write_cache(launcher_dir: &Path, cache: &UsageCache) {
    let Ok(text) = serde_json::to_string(cache) else {
        return;
    };
    let _ = fs::create_dir_all(launcher_dir.join("cache"));
    let _ = fs::write(find_cache_file(launcher_dir), text);
}

fn forget_check_time(launcher_dir: &Path) {
    let cache = read_cache(launcher_dir);
    if cache.checked_ms > 0 {
        write_cache(
            launcher_dir,
            &UsageCache {
                checked_ms: 1,
                ..cache
            },
        );
    }
}

fn is_fresh(cache: &UsageCache, now_ms: i64) -> bool {
    (0..5 * 60 * 1000).contains(&(now_ms - cache.checked_ms))
}

fn is_logged_out(status: &[u8]) -> bool {
    let Ok(status) = serde_json::from_slice::<Value>(status) else {
        return false;
    };
    status["loggedIn"] == Value::Bool(false) && status["apiProvider"] == "firstParty"
}

fn read_usage_answer(answer: &[u8], version: &str, now: &Zoned) -> UsageCache {
    let checked_ms = now.timestamp().as_millisecond();
    let answer: Value = serde_json::from_slice(answer).unwrap_or_default();
    let was_sent_to_a_model = answer["num_turns"].as_u64().is_some_and(|turns| turns > 0);
    if was_sent_to_a_model {
        return UsageCache {
            checked_ms,
            unusable_version: version.to_string(),
            ..UsageCache::default()
        };
    }
    UsageCache {
        checked_ms,
        limits: parse_usage_text(answer["result"].as_str().unwrap_or_default(), now),
        unusable_version: String::new(),
    }
}

fn expects_limits(cache: &UsageCache, now_ms: i64) -> bool {
    let has_no_plan = cache.checked_ms > 0 && cache.limits.is_empty();
    !has_no_plan && !is_fresh(cache, now_ms)
}

fn check_account(
    launcher_dir: &Path,
    is_usage_wanted: bool,
    now: &Zoned,
    ask: &dyn Fn(&[&str]) -> Option<Vec<u8>>,
) -> Option<AccountNews> {
    let version = parse_claude_version(&ask(&["--version"])?)?;
    if is_outdated(&version) {
        return Some(AccountNews::Outdated(version));
    }
    if is_logged_out(&ask(&["auth", "status"])?) {
        return Some(AccountNews::LoggedOut);
    }
    let cache = read_cache(launcher_dir);
    let is_settled =
        is_fresh(&cache, now.timestamp().as_millisecond()) || cache.unusable_version == version;
    if is_settled || !is_usage_wanted {
        return None;
    }
    let answer = ask(&[
        "-p",
        "/usage",
        "--no-session-persistence",
        "--safe-mode",
        "--output-format",
        "json",
    ])?;
    let cache = read_usage_answer(&answer, &version, now);
    write_cache(launcher_dir, &cache);
    Some(AccountNews::Limits(cache.limits))
}

pub struct AccountWatch {
    pub limits: UsageLimits,
    pub started: Instant,
    is_usage_wanted: bool,
    expects_limits: bool,
    login_warning: Option<String>,
    email: Arc<OnceLock<String>>,
    receiver: Option<Receiver<(Option<AccountNews>, Option<String>)>>,
}

impl AccountWatch {
    pub fn start(launcher_dir: &Path, search_path: &OsStr, is_usage_wanted: bool) -> AccountWatch {
        let now_ms = Timestamp::now().as_millisecond();
        let cache = read_cache(launcher_dir);
        let limits = match is_usage_wanted && is_fresh(&cache, now_ms) {
            true => cache.limits.drop_finished(now_ms),
            false => UsageLimits::default(),
        };
        let email = Arc::new(OnceLock::new());
        let found_email = email.clone();
        let (sender, receiver) = mpsc::channel();
        let (launcher_dir, search_path) = (launcher_dir.to_path_buf(), search_path.to_owned());
        thread::spawn(move || {
            let login_end = Cell::new(None);
            let ask = |args: &[&str]| {
                let answer = ask_claude(&search_path, args)?.stdout;
                match args {
                    ["--version"] => remember_version(&answer),
                    ["auth", "status"] => {
                        login_end.set(parse_login_end(&answer));
                        let email = parse_sign_in(&answer).map(|login| login.email);
                        let _ = found_email.set(email.unwrap_or_default());
                    }
                    _ => {}
                }
                Some(answer)
            };
            let news = check_account(&launcher_dir, is_usage_wanted, &Zoned::now(), &ask);
            let login_warning = login_end
                .get()
                .and_then(|ends| take_login_warning(&launcher_dir, ends, &Zoned::now()));
            let event = match news {
                Some(AccountNews::Outdated(_)) => "claude outdated",
                Some(AccountNews::LoggedOut) => "account logged out",
                Some(AccountNews::Limits(_)) => "account limits read",
                Some(AccountNews::Unchanged) | None => "account checked",
            };
            log_event(&launcher_dir, event);
            let _ = sender.send((news, login_warning));
        });
        AccountWatch {
            limits,
            started: Instant::now(),
            is_usage_wanted,
            expects_limits: is_usage_wanted && expects_limits(&cache, now_ms),
            login_warning: None,
            email,
            receiver: Some(receiver),
        }
    }

    pub fn read_email(&self) -> String {
        self.email.get().cloned().unwrap_or_default()
    }

    pub fn is_reading_limits(&self) -> bool {
        let is_patient = self.started.elapsed() < Duration::from_secs(60);
        self.receiver.is_some() && self.expects_limits && is_patient
    }

    pub fn follow_setting(
        &mut self,
        launcher_dir: &Path,
        search_path: &OsStr,
        is_usage_wanted: bool,
    ) {
        if self.is_usage_wanted != is_usage_wanted {
            *self = AccountWatch::start(launcher_dir, search_path, is_usage_wanted);
        }
    }

    pub fn take_login_warning(&mut self) -> Option<String> {
        self.login_warning.take()
    }

    pub fn poll(&mut self) -> Option<AccountNews> {
        let (news, login_warning) = match self.receiver.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            answer => answer.unwrap_or_default(),
        };
        self.receiver = None;
        self.login_warning = login_warning;
        let news = news.unwrap_or(AccountNews::Unchanged);
        self.limits = match news {
            AccountNews::Limits(limits) => limits,
            AccountNews::LoggedOut | AccountNews::Outdated(_) => UsageLimits::default(),
            AccountNews::Unchanged => self.limits,
        };
        Some(news)
    }
}

#[cfg(test)]
mod tests;
