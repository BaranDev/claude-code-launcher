use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::features::all_features;
use crate::skin::builtin_skin;
use crate::term::{Caps, Painter, detect_caps};

fn caps_with(pairs: &[(&str, &str)]) -> Caps {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    detect_caps(
        &move |name| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        },
        true,
        false,
    )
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

fn menu_text(caps: &Caps, size: (usize, usize)) -> String {
    let features = all_features();
    let painter = Painter::new(caps.colors, caps.unicode);
    let colors = builtin_skin().colors;
    let input = StatusInput {
        caps,
        features: &features,
        launcher_dir: Path::new("/home/me/.claude/launcher"),
        colors: &colors,
        painter: &painter,
    };
    status_lines(&input, size)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn lists_every_feature() {
    let text = menu_text(&caps_with(&[]), (120, 40));
    for feature in all_features() {
        assert!(text.contains(feature.name()), "{}", feature.name());
    }
    for section in ["Platform", "Features", "About"] {
        assert!(text.contains(section), "{section}");
    }
}

#[test]
fn shows_override_source() {
    let caps = caps_with(&[("CLAUDE_LAUNCHER_COLORS", "16")]);
    let text = menu_text(&caps, (120, 40));
    assert!(text.contains("16 (CLAUDE_LAUNCHER_COLORS)"));
    let detected = menu_text(&caps_with(&[]), (120, 40));
    assert!(detected.contains("truecolor (detected)"));
}

#[test]
fn ascii_mode_uses_ascii_marks() {
    let caps = caps_with(&[
        ("CLAUDE_LAUNCHER_ASCII", "1"),
        ("CLAUDE_LAUNCHER_COLORS", "16"),
    ]);
    let text = menu_text(&caps, (120, 40));
    assert!(!text.contains('✓'));
    assert!(text.contains("+ "));
    assert!(text.contains("~ "));
    assert!(text.is_ascii());
}

#[test]
fn unicode_mode_uses_check_marks() {
    let caps = caps_with(&[("CLAUDE_LAUNCHER_ASCII", "0")]);
    let text = menu_text(&caps, (120, 40));
    assert!(text.contains('✓'));
}

#[test]
fn small_terminal_marks_intro_unavailable() {
    let text = menu_text(&caps_with(&[]), (50, 15));
    assert!(text.contains("Unavailable: terminal smaller than 60x18"));
}

#[test]
fn about_shows_version_and_paths() {
    let text = menu_text(&caps_with(&[]), (120, 40));
    assert!(text.contains(env!("CARGO_PKG_VERSION")));
    assert!(text.contains("settings.toml"));
    assert!(text.contains("skins"));
}

#[test]
fn status_is_read_only_and_points_to_ctrl_o() {
    let text = menu_text(&caps_with(&[]), (120, 60));
    assert!(text.contains("Ctrl+O opens settings"), "{text}");
    assert!(text.contains("Ctrl+N shows what's new"), "{text}");
    assert!(!text.contains("Animations"));
    assert!(!text.lines().any(|line| line.trim() == "Skins"));
    assert!(!text.contains('▸'));
    let mut state = StatusState::default();
    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Left] {
        assert_eq!(handle_status_key(&mut state, key(code)), StatusStep::Stay);
    }
    let ctrl_a = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
    assert_eq!(handle_status_key(&mut state, ctrl_a), StatusStep::Stay);
}

#[test]
fn too_small_terminal_gets_one_line_message() {
    let narrow = menu_text(&caps_with(&[]), (39, 7));
    assert_eq!(narrow.lines().count(), 1);
    assert!(narrow.starts_with("terminal too small"));
    let roomy = menu_text(&caps_with(&[]), (60, 7));
    assert_eq!(roomy.trim_end(), "terminal too small for the status menu");
}

#[test]
fn every_size_renders_without_panic() {
    let features = all_features();
    let colors = builtin_skin().colors;
    for caps in [caps_with(&[]), caps_with(&[("CLAUDE_LAUNCHER_ASCII", "1")])] {
        let painter = Painter::new(caps.colors, caps.unicode);
        let input = StatusInput {
            caps: &caps,
            features: &features,
            launcher_dir: Path::new("/x"),
            colors: &colors,
            painter: &painter,
        };
        for width in 1..=120 {
            for height in 1..=40 {
                for scroll in [0, 5, 500] {
                    status_lines(&input, (width, height));
                    let placed = place_status_box(&input, (width, height), scroll);
                    assert!(placed.rows.len() <= height);
                    assert!(placed.top + placed.rows.len() <= height.max(1));
                }
            }
        }
    }
}

#[test]
fn placed_box_is_centered_and_fits() {
    let features = all_features();
    let caps = caps_with(&[]);
    let painter = Painter::new(caps.colors, caps.unicode);
    let colors = builtin_skin().colors;
    let input = StatusInput {
        caps: &caps,
        features: &features,
        launcher_dir: Path::new("/x"),
        colors: &colors,
        painter: &painter,
    };
    let placed = place_status_box(&input, (150, 40), 0);
    let width = placed
        .rows
        .iter()
        .map(|row| crate::text::width(&visible_text(row)))
        .max()
        .unwrap();
    assert_eq!(placed.left, (150 - width) / 2);
    let joined = placed
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("Esc"));
}

#[test]
fn up_and_down_scroll_the_facts() {
    let mut state = StatusState::default();
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Down)),
        StatusStep::Redraw
    );
    assert_eq!(state.scroll, 1);
    handle_status_key(&mut state, key(KeyCode::Up));
    handle_status_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.scroll, 0);
}

#[test]
fn escape_f1_and_ctrl_c_close_and_ctrl_o_opens_settings() {
    let mut state = StatusState::default();
    for code in [KeyCode::Esc, KeyCode::F(1)] {
        assert_eq!(handle_status_key(&mut state, key(code)), StatusStep::Close);
    }
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(handle_status_key(&mut state, ctrl_c), StatusStep::Close);
    let ctrl_o = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert_eq!(
        handle_status_key(&mut state, ctrl_o),
        StatusStep::OpenSettings
    );
    let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(
        handle_status_key(&mut state, ctrl_n),
        StatusStep::OpenWhatsNew
    );
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Char('z'))),
        StatusStep::Stay
    );
}
