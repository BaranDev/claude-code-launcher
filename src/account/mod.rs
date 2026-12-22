use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use jiff::Zoned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use self::claude_cli::ask_claude;
use self::limits::{UsageLimits, parse_usage_text};
use crate::log::log_event;
use crate::setup::update::is_newer;

pub mod claude_cli;
pub mod limits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountNews {
    LoggedOut,
    Limits(UsageLimits),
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

fn write_cache(launcher_dir: &Path, cache: &UsageCache) {
    let Ok(text) = serde_json::to_string(cache) else {
        return;
    };
    let _ = fs::create_dir_all(launcher_dir.join("cache"));
    let _ = fs::write(find_cache_file(launcher_dir), text);
}

fn is_fresh(cache: &UsageCache, now_ms: i64) -> bool {
    (0..5 * 60 * 1000).contains(&(now_ms - cache.checked_ms))
}

fn parse_supported_version(output: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(output);
    let version = text.split_whitespace().next()?;
    let starts_with_digit = version.starts_with(|first: char| first.is_ascii_digit());
    let is_supported = starts_with_digit && !is_newer("2.1.317", version);
    is_supported.then(|| version.to_string())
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

fn check_account(
    launcher_dir: &Path,
    now: &Zoned,
    ask: &dyn Fn(&[&str]) -> Option<Vec<u8>>,
) -> Option<AccountNews> {
    let version = parse_supported_version(&ask(&["--version"])?)?;
    if is_logged_out(&ask(&["auth", "status"])?) {
        return Some(AccountNews::LoggedOut);
    }
    let cache = read_cache(launcher_dir);
    if is_fresh(&cache, now.timestamp().as_millisecond()) || cache.unusable_version == version {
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
    receiver: Option<Receiver<AccountNews>>,
}

impl AccountWatch {
    pub fn start(launcher_dir: &Path, search_path: &OsStr) -> AccountWatch {
        let now = Zoned::now();
        let limits = read_cache(launcher_dir)
            .limits
            .drop_finished(now.timestamp().as_millisecond());
        let (sender, receiver) = mpsc::channel();
        let (launcher_dir, search_path) = (launcher_dir.to_path_buf(), search_path.to_owned());
        thread::spawn(move || {
            let ask = |args: &[&str]| ask_claude(&search_path, args).map(|output| output.stdout);
            let Some(news) = check_account(&launcher_dir, &now, &ask) else {
                return;
            };
            let event = match news {
                AccountNews::LoggedOut => "account logged out",
                AccountNews::Limits(_) => "account limits read",
            };
            log_event(&launcher_dir, event);
            let _ = sender.send(news);
        });
        AccountWatch {
            limits,
            receiver: Some(receiver),
        }
    }

    pub fn poll(&mut self) -> Option<AccountNews> {
        let news = self.receiver.as_ref()?.try_recv().ok()?;
        self.receiver = None;
        self.limits = match news {
            AccountNews::Limits(limits) => limits,
            AccountNews::LoggedOut => UsageLimits::default(),
        };
        Some(news)
    }
}

#[cfg(test)]
mod tests;
