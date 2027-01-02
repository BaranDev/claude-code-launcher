use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::log::log_event;
use crate::setup::update::{InstallKind, is_newer};

const CACHE_FILE: &str = "update-check.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCache {
    pub checked_at: u64,
    pub latest: String,
    #[serde(default)]
    pub source: String,
}

pub fn read_cache(launcher_dir: &Path) -> Option<UpdateCache> {
    let text = fs::read_to_string(launcher_dir.join(CACHE_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_cache(launcher_dir: &Path, cache: &UpdateCache) -> io::Result<()> {
    fs::create_dir_all(launcher_dir)?;
    let text = serde_json::to_string(cache).map_err(io::Error::other)?;
    let temporary = launcher_dir.join(format!("{CACHE_FILE}.tmp"));
    fs::write(&temporary, text)?;
    let renamed = fs::rename(&temporary, launcher_dir.join(CACHE_FILE));
    if renamed.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    renamed
}

pub fn is_cache_fresh(cache: &UpdateCache, source: &str, now: u64) -> bool {
    cache.source == source && cache.checked_at <= now && now - cache.checked_at < 10_800
}

pub fn is_check_allowed(is_setting_on: bool, env: &dyn Fn(&str) -> Option<String>) -> bool {
    let is_env_off = env("CLAUDE_LAUNCHER_NO_UPDATE_CHECK").is_some_and(|value| value == "1");
    is_setting_on && !is_env_off
}

pub fn should_offer(latest: &str, current: &str, skip_version: &str) -> bool {
    latest != skip_version && is_newer(latest, current)
}

fn read_clock_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

pub fn start_update_check(
    launcher_dir: PathBuf,
    kind: InstallKind,
    is_forced: bool,
    fetch: impl FnOnce() -> Result<String, String> + Send + 'static,
) -> Receiver<Result<String, String>> {
    let (sender, receiver) = mpsc::channel();
    let now = read_clock_seconds();
    let source = format!("{kind:?}");
    let fresh =
        read_cache(&launcher_dir).filter(|cache| !is_forced && is_cache_fresh(cache, &source, now));
    if let Some(cache) = fresh {
        let _ = sender.send(Ok(cache.latest));
        return receiver;
    }
    thread::spawn(move || {
        let result = fetch();
        if let Ok(latest) = &result {
            log_event(&launcher_dir, &format!("update_check latest={latest}"));
            let cache = UpdateCache {
                checked_at: now,
                latest: latest.clone(),
                source,
            };
            let _ = write_cache(&launcher_dir, &cache);
        }
        let _ = sender.send(result);
    });
    receiver
}
