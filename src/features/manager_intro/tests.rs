use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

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

fn intro_text(has_tabs: bool, size: (usize, usize)) -> String {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let placed = place_intro_box(size, has_tabs, &builtin_skin().colors, &painter);
    placed
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn everyone_sees_it_once_while_the_mode_is_on() {
    let fresh = Settings::default();
    let size = (60, 24);
    assert!(should_introduce(&fresh, size));
    assert!(!should_introduce(&fresh, (59, 24)));
    assert!(!should_introduce(&fresh, (60, 23)));
    let seen = Settings {
        manager_intro_done: true,
        ..Settings::default()
    };
    assert!(!should_introduce(&seen, size));
    let classic = Settings {
        new_view: false,
        ..Settings::default()
    };
    assert!(!should_introduce(&classic, size));
}

#[test]
fn enter_opens_the_video_and_esc_closes() {
    let press = |code, modifiers| handle_intro_key(KeyEvent::new(code, modifiers));
    let none = KeyModifiers::NONE;
    assert_eq!(press(KeyCode::Enter, none), Some(IntroAnswer::OpenVideo));
    assert_eq!(press(KeyCode::Esc, none), Some(IntroAnswer::Close));
    assert_eq!(press(KeyCode::Char('c'), none), None);
    assert_eq!(
        press(KeyCode::Char('c'), KeyModifiers::CONTROL),
        Some(IntroAnswer::Close)
    );
}

#[test]
fn the_card_teaches_the_keys_and_offers_the_video() {
    let shown = intro_text(true, (88, 30));
    for words in [
        "Introducing Agent manager mode",
        "Enter    opens a chat in its own tab",
        "Alt+0    goes Home, your chats keep working",
        "F2       puts chats side by side",
        "Ctrl+E   undo, read, search or save a chat",
        "Turn this off in Ctrl+O",
        "Enter  open video",
        "Esc  close",
    ] {
        assert!(shown.contains(words), "{words}\n{shown}");
    }
}

#[test]
fn nothing_about_tabs_is_promised_where_tabs_cannot_run() {
    let shown = intro_text(false, (88, 30));
    assert!(shown.contains("opens a chat"), "{shown}");
    for words in ["tab", "Alt+", "F2", "pop-up"] {
        assert!(!shown.contains(words), "{words}\n{shown}");
    }
}

#[test]
fn the_card_fits_a_narrow_window() {
    let shown = intro_text(true, (60, 24));
    assert!(shown.contains("Enter  open video"), "{shown}");
    assert!(shown.contains("Want the classic look?"), "{shown}");
}
