use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Chat;
use crate::setup::claude_settings::{
    find_settings_file, read_user_settings, save_changed_settings,
};

pub const DEFAULT_KEEP_DAYS: i64 = 30;
pub const LONG_KEEP_DAYS: i64 = 3650;
const KEY: &str = "cleanupPeriodDays";
const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepSource {
    Company,
    User,
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepLimit {
    pub days: i64,
    pub source: KeepSource,
}

fn find_company_settings_file() -> PathBuf {
    PathBuf::from(match std::env::consts::OS {
        "windows" => "C:\\Program Files\\ClaudeCode\\managed-settings.json",
        "macos" => "/Library/Application Support/ClaudeCode/managed-settings.json",
        _ => "/etc/claude-code/managed-settings.json",
    })
}

fn read_days(path: &Path) -> Option<i64> {
    let value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    value[KEY].as_i64().filter(|days| *days >= 1)
}

fn choose_limit(company: Option<i64>, user: Option<i64>) -> KeepLimit {
    match (company, user) {
        (Some(days), _) => KeepLimit {
            days,
            source: KeepSource::Company,
        },
        (None, Some(days)) => KeepLimit {
            days,
            source: KeepSource::User,
        },
        (None, None) => KeepLimit {
            days: DEFAULT_KEEP_DAYS,
            source: KeepSource::Default,
        },
    }
}

pub fn read_keep_limit(claude_dir: &Path) -> KeepLimit {
    choose_limit(
        read_days(&find_company_settings_file()),
        read_days(&find_settings_file(claude_dir)),
    )
}

pub fn raise_keep_days(claude_dir: &Path, days: i64) -> Result<(), String> {
    let path = find_settings_file(claude_dir);
    let before = read_user_settings(&path)?;
    let mut after = before.clone().unwrap_or_else(|| json!({}));
    let root = after
        .as_object_mut()
        .ok_or_else(|| "settings.json is not a JSON object".to_string())?;
    if root.get(KEY).and_then(Value::as_i64) >= Some(days) {
        return Ok(());
    }
    root.insert(KEY.to_string(), json!(days));
    save_changed_settings(&path, before.as_ref(), &after)
}

pub fn find_longer_keep(days: i64) -> Option<i64> {
    [90, 365, LONG_KEEP_DAYS]
        .into_iter()
        .find(|step| *step > days)
}

pub fn describe_keep_days(days: i64) -> String {
    match days {
        1 => "1 day".to_string(),
        365 => "1 year".to_string(),
        LONG_KEEP_DAYS => "10 years".to_string(),
        36_500.. => "forever".to_string(),
        days => format!("{days} days"),
    }
}

pub fn count_days_left(modified_ms: i64, keep_days: i64, now_ms: i64) -> i64 {
    let ends_ms = modified_ms.saturating_add(keep_days.saturating_mul(DAY_MS));
    ends_ms.saturating_sub(now_ms).max(0) / DAY_MS
}

pub fn mark_expiring_chats<'a>(
    chats: impl IntoIterator<Item = &'a mut Chat>,
    keep_days: i64,
    now_ms: i64,
) {
    for chat in chats {
        let left = count_days_left(chat.modified_ms, keep_days, now_ms);
        chat.days_left = (left <= 7).then_some(left);
    }
}

pub fn count_expiring_chats(chats: &[Chat]) -> usize {
    chats.iter().filter(|chat| chat.days_left.is_some()).count()
}

pub fn describe_days_left(days: i64) -> String {
    match days {
        0 => "Gets auto-deleted today".to_string(),
        1 => "Gets auto-deleted in 1 day".to_string(),
        days => format!("Gets auto-deleted in {days} days"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_30_days_until_someone_sets_it() {
        assert_eq!(choose_limit(None, None).days, 30);
        assert_eq!(choose_limit(None, Some(90)).source, KeepSource::User);
        assert_eq!(choose_limit(Some(10), Some(90)).days, 10);
    }

    #[test]
    fn raising_keeps_every_other_setting_and_a_copy() {
        let claude = tempfile::tempdir().unwrap();
        let path = claude.path().join("settings.json");
        fs::write(&path, "{\"theme\":\"dark\",\"hooks\":{\"Stop\":[]}}").unwrap();
        raise_keep_days(claude.path(), LONG_KEEP_DAYS).unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["theme"], "dark");
        assert!(saved["hooks"]["Stop"].is_array());
        assert_eq!(saved[KEY], LONG_KEEP_DAYS);
        assert!(claude.path().join("settings.json.launcher-backup").exists());
    }

    #[test]
    fn a_longer_limit_is_never_lowered() {
        let claude = tempfile::tempdir().unwrap();
        let path = claude.path().join("settings.json");
        fs::write(&path, "{\"cleanupPeriodDays\":99999999}").unwrap();
        raise_keep_days(claude.path(), LONG_KEEP_DAYS).unwrap();
        assert_eq!(read_days(&path), Some(99_999_999));
    }

    #[test]
    fn a_missing_settings_file_is_created_and_a_broken_one_is_left_alone() {
        let claude = tempfile::tempdir().unwrap();
        raise_keep_days(claude.path(), 90).unwrap();
        let path = claude.path().join("settings.json");
        assert_eq!(read_days(&path), Some(90));
        fs::write(&path, "{ not json").unwrap();
        assert!(raise_keep_days(claude.path(), 365).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn days_left_count_down_and_stop_at_zero() {
        assert_eq!(count_days_left(0, 30, 25 * DAY_MS), 5);
        assert_eq!(count_days_left(0, 30, 45 * DAY_MS), 0);
        assert!(count_days_left(0, i64::MAX, DAY_MS) > 1000);
    }

    #[test]
    fn only_chats_in_their_last_week_are_marked() {
        let mut chats = vec![Chat::default(), Chat::default()];
        chats[1].modified_ms = 20 * DAY_MS;
        mark_expiring_chats(&mut chats, 30, 25 * DAY_MS);
        assert_eq!(chats[0].days_left, Some(5));
        assert_eq!(chats[1].days_left, None);
        assert_eq!(count_expiring_chats(&chats), 1);
    }

    #[test]
    fn the_limit_only_steps_up() {
        assert_eq!(find_longer_keep(30), Some(90));
        assert_eq!(find_longer_keep(100), Some(365));
        assert_eq!(find_longer_keep(365), Some(3650));
        assert_eq!(find_longer_keep(99_999_999), None);
        assert_eq!(describe_keep_days(99_999_999), "forever");
        assert_eq!(describe_keep_days(30), "30 days");
    }

    #[test]
    fn the_warning_reads_naturally() {
        assert_eq!(describe_days_left(0), "Gets auto-deleted today");
        assert_eq!(describe_days_left(1), "Gets auto-deleted in 1 day");
        assert_eq!(describe_days_left(5), "Gets auto-deleted in 5 days");
    }
}
