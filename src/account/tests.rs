use std::cell::RefCell;

use super::limits::{LimitWindow, describe_reset};
use super::*;

const USAGE: &str = "You are currently using your subscription to power your Claude Code usage\n\nCurrent session: 19% used · resets Dec 22, 12:50pm (Europe/Bucharest)\nCurrent week (all models): 86% used · resets Dec 25, 11pm (Europe/Bucharest)\nCurrent week (Fable): 0% used · resets Dec 25, 11pm (Europe/Bucharest)\n\nLast 24h · 4797 requests\n  92%  Check which models your subagents use\n";

fn at(text: &str) -> Zoned {
    text.parse().unwrap()
}

fn morning() -> Zoned {
    at("2026-12-22T10:30[Europe/Bucharest]")
}

fn ms(text: &str) -> Option<i64> {
    Some(at(text).timestamp().as_millisecond())
}

fn answer(turns: u64, result: &str) -> Vec<u8> {
    serde_json::json!({ "num_turns": turns, "result": result })
        .to_string()
        .into_bytes()
}

struct FakeClaude {
    version: &'static str,
    status: &'static str,
    usage: Vec<u8>,
    asked: RefCell<Vec<String>>,
}

impl FakeClaude {
    fn new(version: &'static str, status: &'static str, usage: Vec<u8>) -> FakeClaude {
        FakeClaude {
            version,
            status,
            usage,
            asked: RefCell::default(),
        }
    }

    fn check(&self, launcher_dir: &Path, now: &Zoned) -> Option<AccountNews> {
        self.check_wanted(launcher_dir, now, true)
    }

    fn check_wanted(
        &self,
        launcher_dir: &Path,
        now: &Zoned,
        is_usage_wanted: bool,
    ) -> Option<AccountNews> {
        check_account(launcher_dir, is_usage_wanted, now, &|args| {
            self.asked.borrow_mut().push(args[0].to_string());
            match args[0] {
                "--version" => Some(self.version.as_bytes().to_vec()),
                "auth" => Some(self.status.as_bytes().to_vec()),
                _ => Some(self.usage.clone()),
            }
        })
    }
}

const LOGGED_IN: &str = r#"{"loggedIn":true,"apiProvider":"firstParty"}"#;
const LOGGED_OUT: &str = r#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#;

#[test]
fn both_limits_and_their_reset_times_are_read() {
    let limits = parse_usage_text(USAGE, &morning());
    assert_eq!(
        limits.five_hour,
        Some(LimitWindow {
            used_percent: 19,
            resets_ms: ms("2026-12-22T12:50[Europe/Bucharest]"),
        })
    );
    assert_eq!(
        limits.seven_day,
        Some(LimitWindow {
            used_percent: 86,
            resets_ms: ms("2026-12-25T23:00[Europe/Bucharest]"),
        })
    );
}

#[test]
fn other_ways_to_write_the_reset_time_work() {
    let read = |line: &str, now: &Zoned| {
        parse_usage_text(&format!("Current session: 5% used · resets {line}"), now)
            .five_hour
            .unwrap()
            .resets_ms
    };
    let now = morning();
    assert_eq!(read("1am", &now), ms("2026-12-23T01:00[Europe/Bucharest]"));
    assert_eq!(
        read("12:50pm (Europe/Bucharest)", &now),
        ms("2026-12-22T12:50[Europe/Bucharest]")
    );
    assert_eq!(
        read("Jan 2 at 9am (Europe/Bucharest)", &now),
        ms("2027-01-02T09:00[Europe/Bucharest]")
    );
    assert_eq!(
        read("Jan 2, 2027, 12am (Europe/Bucharest)", &now),
        ms("2027-01-02T00:00[Europe/Bucharest]")
    );
    assert_eq!(
        read("Jan 2, 2027 at 9:30am (Europe/Bucharest)", &now),
        ms("2027-01-02T09:30[Europe/Bucharest]")
    );
    assert_eq!(read("soon", &now), None);
}

#[test]
fn text_without_plan_limits_gives_nothing() {
    let limits = parse_usage_text("Estimated cost: $0.0000\nUsage: 0 input", &morning());
    assert!(limits.is_empty());
}

#[test]
fn a_window_that_was_reset_is_dropped() {
    let limits = parse_usage_text(USAGE, &morning());
    let later = ms("2026-12-22T13:00[Europe/Bucharest]").unwrap();
    let left = limits.drop_finished(later);
    assert_eq!(left.five_hour, None);
    assert_eq!(left.seven_day, limits.seven_day);
}

#[test]
fn a_reset_today_shows_the_hour_and_a_later_one_the_day_too() {
    let now = morning();
    let limits = parse_usage_text(USAGE, &now);
    let show = |window: Option<LimitWindow>| describe_reset(window?.resets_ms?, &now);
    assert_eq!(show(limits.five_hour), Some("12:50pm".to_string()));
    assert_eq!(show(limits.seven_day), Some("Fri 11:00pm".to_string()));
}

#[test]
fn a_logged_out_user_is_reported_and_usage_is_not_asked() {
    let root = tempfile::tempdir().unwrap();
    let claude = FakeClaude::new("2.1.355 (Claude Code)", LOGGED_OUT, answer(0, USAGE));
    assert_eq!(
        claude.check(root.path(), &morning()),
        Some(AccountNews::LoggedOut)
    );
    assert_eq!(*claude.asked.borrow(), ["--version", "auth"]);
}

#[test]
fn other_providers_and_unreadable_answers_do_not_count_as_logged_out() {
    assert!(!is_logged_out(
        br#"{"loggedIn":false,"apiProvider":"bedrock"}"#
    ));
    assert!(!is_logged_out(b"error: unknown command"));
    assert!(!is_logged_out(LOGGED_IN.as_bytes()));
}

#[test]
fn limits_are_kept_for_five_minutes() {
    let root = tempfile::tempdir().unwrap();
    let claude = FakeClaude::new("2.1.355", LOGGED_IN, answer(0, USAGE));
    let now = morning();
    let limits = parse_usage_text(USAGE, &now);
    assert_eq!(
        claude.check(root.path(), &now),
        Some(AccountNews::Limits(limits))
    );
    assert_eq!(read_cache(root.path()).limits, limits);
    assert_eq!(
        claude.check(root.path(), &at("2026-12-22T10:34[Europe/Bucharest]")),
        None
    );
    assert!(
        claude
            .check(root.path(), &at("2026-12-22T10:36[Europe/Bucharest]"))
            .is_some()
    );
}

#[test]
fn a_version_that_sends_usage_to_a_model_is_never_asked_again() {
    let root = tempfile::tempdir().unwrap();
    let claude = FakeClaude::new("2.1.355", LOGGED_IN, answer(1, "I cannot run that"));
    claude.check(root.path(), &morning());
    let next_day = at("2026-12-23T10:30[Europe/Bucharest]");
    assert_eq!(claude.check(root.path(), &next_day), None);
    let asked_usage = claude
        .asked
        .borrow()
        .iter()
        .filter(|arg| *arg == "-p")
        .count();
    assert_eq!(asked_usage, 1);
    let updated = FakeClaude::new("2.1.356", LOGGED_IN, answer(0, USAGE));
    assert!(updated.check(root.path(), &next_day).is_some());
}

#[test]
fn an_outdated_claude_is_reported_and_nothing_else_is_asked() {
    let root = tempfile::tempdir().unwrap();
    let outdated = Some(AccountNews::Outdated("2.1.334".to_string()));
    let cases = [
        ("2.1.334 (Claude Code)", outdated),
        ("", None),
        ("error", None),
    ];
    for (version, news) in cases {
        let claude = FakeClaude::new(version, LOGGED_OUT, answer(0, USAGE));
        assert_eq!(claude.check(root.path(), &morning()), news, "{version}");
        assert_eq!(*claude.asked.borrow(), ["--version"]);
    }
}

fn wait_for_news(watch: &mut AccountWatch) -> AccountNews {
    for _ in 0..200 {
        if let Some(news) = watch.poll() {
            return news;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("no answer");
}

#[test]
fn the_loader_stops_when_there_is_no_claude_to_ask() {
    let root = tempfile::tempdir().unwrap();
    let mut watch = AccountWatch::start(root.path(), OsStr::new("/nowhere/at/all"), true);
    assert!(watch.is_reading_limits());
    assert_eq!(wait_for_news(&mut watch), AccountNews::Unchanged);
    assert!(!watch.is_reading_limits());
    assert!(watch.limits.is_empty());
    assert_eq!(watch.poll(), None);
}

#[test]
fn turned_off_limits_are_neither_asked_nor_shown() {
    let root = tempfile::tempdir().unwrap();
    let claude = FakeClaude::new("2.1.355", LOGGED_IN, answer(0, USAGE));
    assert_eq!(claude.check_wanted(root.path(), &morning(), false), None);
    assert_eq!(*claude.asked.borrow(), ["--version", "auth"]);

    let known = UsageCache {
        checked_ms: 1,
        limits: UsageLimits {
            seven_day: Some(LimitWindow {
                used_percent: 86,
                resets_ms: None,
            }),
            ..UsageLimits::default()
        },
        ..UsageCache::default()
    };
    write_cache(root.path(), &known);
    let nowhere = OsStr::new("/nowhere/at/all");
    let mut watch = AccountWatch::start(root.path(), nowhere, false);
    assert!(watch.limits.is_empty());
    assert!(!watch.is_reading_limits());
    watch.follow_setting(root.path(), nowhere, true);
    assert!(watch.limits.is_empty());
    assert!(watch.is_reading_limits());
    watch.follow_setting(root.path(), nowhere, false);
    assert!(!watch.is_reading_limits());
}

#[test]
fn the_loader_shows_only_when_limits_are_likely_to_come() {
    let now_ms = 10_000_000;
    let checked = |checked_ms, limits| UsageCache {
        checked_ms,
        limits,
        ..UsageCache::default()
    };
    let known = parse_usage_text(USAGE, &morning());
    assert!(expects_limits(&UsageCache::default(), now_ms));
    assert!(expects_limits(&checked(1, known), now_ms));
    assert!(!expects_limits(&checked(now_ms - 1000, known), now_ms));
    assert!(!expects_limits(&checked(1, UsageLimits::default()), now_ms));
}

#[test]
fn old_limits_stay_hidden_until_new_ones_arrive() {
    let root = tempfile::tempdir().unwrap();
    let nowhere = OsStr::new("/nowhere/at/all");
    let now_ms = Timestamp::now().as_millisecond();
    let saved = |minutes: i64| UsageCache {
        checked_ms: now_ms - minutes * 60_000,
        limits: UsageLimits {
            five_hour: None,
            seven_day: Some(LimitWindow {
                used_percent: 87,
                resets_ms: Some(now_ms + 86_400_000),
            }),
        },
        unusable_version: String::new(),
    };
    write_cache(root.path(), &saved(6));
    let watch = AccountWatch::start(root.path(), nowhere, true);
    assert!(watch.limits.is_empty());
    assert!(watch.is_reading_limits());
    write_cache(root.path(), &saved(2));
    let watch = AccountWatch::start(root.path(), nowhere, true);
    assert_eq!(watch.limits, saved(2).limits);
    assert!(!watch.is_reading_limits());
}
