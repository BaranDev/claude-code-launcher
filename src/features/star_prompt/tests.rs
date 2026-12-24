use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::star_prompt::*;
use crate::settings::Settings;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::CONTROL)
}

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

fn star_text(unicode: bool, size: (usize, usize)) -> String {
    let painter = Painter::new(ColorMode::TrueColor, unicode);
    let colors = builtin_skin().colors;
    place_star_box(size, &colors, &painter)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

fn flowing_text(text: &str) -> String {
    text.lines()
        .map(|line| line.trim_matches(|glyph: char| glyph == '│' || glyph.is_whitespace()))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn counts_the_starts_and_asks_on_the_fifth() {
    let mut settings = Settings::default();
    for start in 1..=4 {
        assert!(!count_boot(&mut settings), "start {start}");
        assert_eq!(settings.boot_count, start);
    }
    assert!(count_boot(&mut settings));
    assert_eq!(settings.boot_count, 5);
}

#[test]
fn starts_after_the_prompt_is_done_are_never_counted() {
    let mut settings = Settings {
        boot_count: 5,
        ..Settings::default()
    };
    mark_star_prompt_done(&mut settings);
    assert!(settings.star_prompt_done);
    assert_eq!(settings.boot_count, 0);
    for _ in 6..=20 {
        assert!(!count_boot(&mut settings));
    }
    assert_eq!(settings.boot_count, 0);
}

#[test]
fn the_boot_count_saturates_instead_of_overflowing() {
    let mut settings = Settings {
        boot_count: u8::MAX,
        ..Settings::default()
    };
    assert!(!count_boot(&mut settings));
    assert_eq!(settings.boot_count, u8::MAX);
}

#[test]
fn a_settings_file_from_before_the_prompt_loads_with_defaults() {
    let launcher = tempfile::tempdir().unwrap();
    let claude = tempfile::tempdir().unwrap();
    std::fs::write(
        launcher.path().join("settings.toml"),
        "skin = \"synthwave\"\nlast_run_version = \"1.1.1\"\n",
    )
    .unwrap();
    let loaded = Settings::load(launcher.path(), claude.path());
    assert_eq!(loaded.boot_count, 0);
    assert!(!loaded.star_prompt_done);
    assert_eq!(loaded.last_run_version, "1.1.1");
}

#[test]
fn the_box_has_the_exact_copy_and_footer() {
    let text = star_text(true, (100, 30));
    let flowing = flowing_text(&text);
    assert!(text.contains("Thank you"), "{text}");
    assert!(
        flowing.contains(
            "Thanks for using Claude Launcher. I hope it makes getting back into your chats a little easier every day."
        ),
        "{text}"
    );
    assert!(
        flowing.contains("If it does, a star on GitHub helps other people find it."),
        "{text}"
    );
    assert!(
        flowing.contains("- \u{2897}\u{28f6}\u{287a}Barandev"),
        "{text}"
    );
    assert!(text.contains(" Enter  open GitHub    Esc  close"), "{text}");
}

#[test]
fn the_box_text_passes_the_prose_rules() {
    for unicode in [true, false] {
        let text = star_text(unicode, (100, 30));
        assert!(!text.contains('\u{2014}'), "{text}");
        assert!(!text.contains(';'), "{text}");
        assert!(!text.contains(':'), "{text}");
    }
}

#[test]
fn the_signature_is_plain_ascii_without_unicode() {
    let plain = star_text(false, (100, 30));
    assert!(plain.is_ascii(), "{plain}");
    assert!(plain.contains("- Barandev"), "{plain}");
    assert!(
        plain.contains("[Enter] open GitHub   [Esc] close"),
        "{plain}"
    );
}

#[test]
fn enter_opens_the_page_and_esc_closes() {
    assert_eq!(
        handle_star_key(key(KeyCode::Enter)),
        Some(StarAnswer::OpenPage)
    );
    assert_eq!(handle_star_key(key(KeyCode::Esc)), Some(StarAnswer::Close));
    assert_eq!(
        handle_star_key(ctrl(KeyCode::Char('c'))),
        Some(StarAnswer::Close)
    );
    assert_eq!(handle_star_key(key(KeyCode::Char('x'))), None);
}

#[test]
fn renders_every_size_without_panic() {
    let colors = builtin_skin().colors;
    for unicode in [true, false] {
        let painter = Painter::new(ColorMode::TrueColor, unicode);
        for width in 1..=100 {
            for height in 1..=30 {
                let placed = place_star_box((width, height), &colors, &painter);
                assert!(placed.rows.len() <= height);
            }
        }
    }
}
