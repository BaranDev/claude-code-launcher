use std::fs;
use std::path::Path;

use jiff::{Timestamp, Zoned};
use serde_json::Value;

pub fn parse_login_end(status: &[u8]) -> Option<Timestamp> {
    let status: Value = serde_json::from_slice(status).ok()?;
    status["loginExpiresAt"].as_str()?.parse().ok()
}

fn describe_login_end(ends: Timestamp, now: &Zoned) -> Option<String> {
    let hours_left = (ends.as_second() - now.timestamp().as_second()) / 3600;
    (0..7 * 24).contains(&hours_left).then(|| {
        let day = ends.to_zoned(now.time_zone().clone()).strftime("%b %-d");
        format!("Your Claude login ends by {day}. Sign in again in Ctrl+O, under Accounts.")
    })
}

pub fn take_login_warning(launcher_dir: &Path, ends: Timestamp, now: &Zoned) -> Option<String> {
    let warning = describe_login_end(ends, now)?;
    let folder = launcher_dir.join("cache");
    let file = folder.join("login-warning.txt");
    let shown = format!("{} {ends}", now.date());
    if fs::read_to_string(&file).is_ok_and(|last| last == shown) {
        return None;
    }
    let _ = fs::create_dir_all(folder);
    let _ = fs::write(file, shown);
    Some(warning)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    #[test]
    fn the_login_end_is_read_only_when_claude_gives_one() {
        let status = br#"{"loggedIn":true,"loginExpiresAt":"2027-01-07T02:24:01.000Z"}"#;
        assert_eq!(
            parse_login_end(status),
            Some("2027-01-07T02:24:01Z".parse().unwrap())
        );
        for status in [
            br#"{"loggedIn":true}"#.as_slice(),
            br#"{"loginExpiresAt":null}"#,
            br#"{"loginExpiresAt":"soon"}"#,
            b"not json",
        ] {
            assert_eq!(parse_login_end(status), None);
        }
    }

    #[test]
    fn the_warning_comes_in_the_last_seven_days_and_once_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let ends = at("2027-01-07T05:24[Europe/Istanbul]").timestamp();
        let warn = |now: &str| take_login_warning(dir.path(), ends, &at(now));
        assert_eq!(warn("2026-12-30T15:00[Europe/Istanbul]"), None);
        assert_eq!(
            warn("2027-01-01T09:00[Europe/Istanbul]").as_deref(),
            Some("Your Claude login ends by Jan 7. Sign in again in Ctrl+O, under Accounts.")
        );
        assert_eq!(warn("2027-01-01T22:00[Europe/Istanbul]"), None);
        assert!(warn("2027-01-02T09:00[Europe/Istanbul]").is_some());
        assert_eq!(warn("2027-01-08T09:00[Europe/Istanbul]"), None);
    }

    #[test]
    fn another_account_is_warned_on_the_same_day() {
        let dir = tempfile::tempdir().unwrap();
        let now = at("2027-01-01T09:00[Europe/Istanbul]");
        let ends = |text: &str| at(text).timestamp();
        let work = ends("2027-01-05T10:00[Europe/Istanbul]");
        let home = ends("2027-01-06T10:00[Europe/Istanbul]");
        assert!(take_login_warning(dir.path(), work, &now).is_some());
        assert!(take_login_warning(dir.path(), home, &now).is_some());
    }
}
