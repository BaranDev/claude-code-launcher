use super::*;
use crate::skin::builtin_skin;
use crate::term::ColorMode;

fn visible_text(line: &str) -> String {
    let mut text = String::new();
    let mut in_escape = false;
    for glyph in line.chars() {
        match (in_escape, glyph) {
            (true, 'm') => in_escape = false,
            (true, _) => {}
            (false, '\x1b') => in_escape = true,
            (false, _) => text.push(glyph),
        }
    }
    text
}

fn box_text(counts: ChatCounts, size: (usize, usize)) -> String {
    let painter = Painter::new(ColorMode::TrueColor, true);
    place_keep_box(size, counts, &builtin_skin().colors, &painter)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

fn ready_settings() -> Settings {
    Settings {
        welcome_done: true,
        ..Settings::default()
    }
}

#[test]
fn it_asks_once_and_only_people_on_the_default_limit() {
    let mut settings = ready_settings();
    assert!(should_ask(&settings, KeepSource::Default));
    assert!(!should_ask(&settings, KeepSource::User));
    assert!(!should_ask(&settings, KeepSource::Company));
    settings.keep_prompt_done = true;
    assert!(!should_ask(&settings, KeepSource::Default));
    assert!(!should_ask(&Settings::default(), KeepSource::Default));
}

#[test]
fn the_box_counts_only_what_is_there() {
    let some = box_text(
        ChatCounts {
            expiring: 12,
            gone: 1,
        },
        (100, 30),
    );
    assert!(some.contains("12 of your chats get auto-deleted this week."));
    assert!(some.contains("1 older chat is already gone."));
    assert!(some.contains(" Enter  keep my chats    Esc  change nothing"));
    let none = box_text(ChatCounts::default(), (100, 30));
    assert!(!none.contains("gone"));
    assert!(!none.contains("this week"));
}

#[test]
fn keeping_raises_the_limit_and_clears_the_warnings() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let mut settings = ready_settings();
    let mut chats = vec![Chat {
        modified_ms: jiff::Timestamp::now().as_millisecond(),
        days_left: Some(2),
        ..Chat::default()
    }];
    let warning = apply_answer(KeepAnswer::Keep, &mut settings, &mut chats, &launcher);
    assert_eq!(warning, None);
    assert_eq!(read_keep_limit(root.path()).days, LONG_KEEP_DAYS);
    assert_eq!(chats[0].days_left, None);
    assert!(settings.keep_prompt_done);
}

#[test]
fn leaving_it_changes_nothing_in_claude() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let mut settings = ready_settings();
    apply_answer(KeepAnswer::NotNow, &mut settings, &mut [], &launcher);
    assert!(!root.path().join("settings.json").exists());
    assert!(settings.keep_prompt_done);
}

#[test]
fn a_settings_file_we_cannot_read_is_reported_and_asked_again() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("settings.json"), "{ broken").unwrap();
    let mut settings = ready_settings();
    let launcher = root.path().join("launcher");
    let warning = apply_answer(KeepAnswer::Keep, &mut settings, &mut [], &launcher);
    assert!(warning.is_some());
    assert!(!settings.keep_prompt_done);
}

#[test]
fn every_size_draws_and_the_copy_follows_the_prose_rules() {
    let counts = ChatCounts {
        expiring: 3,
        gone: 9,
    };
    for width in 1..=100 {
        for height in 1..=30 {
            let text = box_text(counts, (width, height));
            assert!(!text.contains(['\u{2014}', ';', ':']), "{text}");
        }
    }
}
