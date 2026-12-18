use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::features::all_features;
use crate::skin::{SkinEntry, SkinIssue, builtin_skin};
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

fn entry(name: &str, issues: Vec<SkinIssue>) -> SkinEntry {
    SkinEntry {
        name: name.to_string(),
        author: "someone".to_string(),
        builtin: name == "synthwave",
        issues,
    }
}

fn menu_text(caps: &Caps, size: (usize, usize), skins: &[SkinEntry], selected: usize) -> String {
    let features = all_features();
    let painter = Painter::new(caps.colors, caps.unicode);
    let colors = builtin_skin().colors;
    let settings = Settings::default();
    let input = StatusInput {
        caps,
        features: &features,
        skins,
        settings: &settings,
        launcher_dir: Path::new("/home/me/.claude/launcher"),
        colors: &colors,
        painter: &painter,
    };
    status_lines(&input, size, selected)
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
    let text = menu_text(&caps_with(&[]), (120, 40), &[entry("synthwave", vec![])], 0);
    for feature in all_features() {
        assert!(text.contains(feature.name()), "{}", feature.name());
    }
    for section in ["Platform", "Features", "Skins", "Settings"] {
        assert!(text.contains(section), "{section}");
    }
}

#[test]
fn shows_override_source() {
    let caps = caps_with(&[("CLAUDE_LAUNCHER_COLORS", "16")]);
    let text = menu_text(&caps, (120, 40), &[], 0);
    assert!(text.contains("16 (CLAUDE_LAUNCHER_COLORS)"));
    let detected = menu_text(&caps_with(&[]), (120, 40), &[], 0);
    assert!(detected.contains("truecolor (detected)"));
}

#[test]
fn ascii_mode_uses_ascii_marks() {
    let caps = caps_with(&[
        ("CLAUDE_LAUNCHER_ASCII", "1"),
        ("CLAUDE_LAUNCHER_COLORS", "16"),
    ]);
    let text = menu_text(&caps, (120, 40), &[], 0);
    assert!(!text.contains('✓'));
    assert!(text.contains("+ "));
    assert!(text.contains("~ "));
    assert!(text.is_ascii());
}

#[test]
fn unicode_mode_uses_check_marks() {
    let caps = caps_with(&[("CLAUDE_LAUNCHER_ASCII", "0")]);
    let text = menu_text(&caps, (120, 40), &[], 0);
    assert!(text.contains('✓'));
}

#[test]
fn broken_skin_shows_reason() {
    let broken = entry(
        "broken",
        vec![SkinIssue {
            path: "layer".to_string(),
            message: "logo.png missing".to_string(),
        }],
    );
    let text = menu_text(&caps_with(&[]), (120, 40), &[broken], 0);
    assert!(text.contains("broken"));
    assert!(text.contains("logo.png missing"));
}

#[test]
fn small_terminal_marks_intro_unavailable() {
    let text = menu_text(&caps_with(&[]), (50, 15), &[], 0);
    assert!(text.contains("Unavailable: terminal smaller than 60x18"));
}

#[test]
fn settings_show_version_and_paths() {
    let text = menu_text(&caps_with(&[]), (120, 40), &[], 0);
    assert!(text.contains(env!("CARGO_PKG_VERSION")));
    assert!(text.contains("settings.toml"));
    assert!(text.contains("skins"));
    assert!(text.contains("Animations"));
}

#[test]
fn active_skin_is_marked() {
    let text = menu_text(&caps_with(&[]), (120, 40), &[entry("synthwave", vec![])], 0);
    assert!(text.contains("active"));
}

#[test]
fn too_small_terminal_gets_one_line_message() {
    let narrow = menu_text(&caps_with(&[]), (39, 7), &[], 0);
    assert_eq!(narrow.lines().count(), 1);
    assert!(narrow.starts_with("terminal too small"));
    let roomy = menu_text(&caps_with(&[]), (60, 7), &[], 0);
    assert_eq!(roomy.trim_end(), "terminal too small for the status menu");
}

#[test]
fn every_size_renders_without_panic() {
    let skins = [entry("synthwave", vec![]), entry("mine", vec![])];
    let features = all_features();
    let colors = builtin_skin().colors;
    let settings = Settings::default();
    for caps in [caps_with(&[]), caps_with(&[("CLAUDE_LAUNCHER_ASCII", "1")])] {
        let painter = Painter::new(caps.colors, caps.unicode);
        let input = StatusInput {
            caps: &caps,
            features: &features,
            skins: &skins,
            settings: &settings,
            launcher_dir: Path::new("/x"),
            colors: &colors,
            painter: &painter,
        };
        for width in 1..=120 {
            for height in 1..=40 {
                for selected in [0, skins.len(), skins.len() + 1] {
                    status_lines(&input, (width, height), selected);
                    let placed = place_status_box(&input, (width, height), selected);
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
    let settings = Settings::default();
    let skins = [entry("synthwave", vec![])];
    let input = StatusInput {
        caps: &caps,
        features: &features,
        skins: &skins,
        settings: &settings,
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
fn keys_move_between_rows_and_wrap() {
    let mut state = MenuState {
        selected: 0,
        animations: true,
    };
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Down), 2),
        StatusStep::Redraw
    );
    assert_eq!(state.selected, 1);
    handle_status_key(&mut state, key(KeyCode::Down), 2);
    assert_eq!(state.selected, 2);
    handle_status_key(&mut state, key(KeyCode::Down), 2);
    assert_eq!(state.selected, 0);
    handle_status_key(&mut state, key(KeyCode::Up), 2);
    assert_eq!(state.selected, 2);
}

#[test]
fn enter_applies_a_skin_or_flips_animations() {
    let mut state = MenuState {
        selected: 1,
        animations: true,
    };
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Enter), 2),
        StatusStep::Apply(1)
    );
    state.selected = 2;
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Enter), 2),
        StatusStep::Redraw
    );
    assert!(!state.animations);
}

#[test]
fn escape_and_ctrl_c_close_the_menu() {
    let mut state = MenuState {
        selected: 0,
        animations: true,
    };
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Esc), 1),
        StatusStep::Close
    );
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(handle_status_key(&mut state, ctrl_c, 1), StatusStep::Close);
    assert_eq!(
        handle_status_key(&mut state, key(KeyCode::Char('z')), 1),
        StatusStep::Stay
    );
}

#[test]
fn ctrl_a_flips_animations() {
    let mut state = MenuState {
        selected: 0,
        animations: true,
    };
    let ctrl_a = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
    assert_eq!(handle_status_key(&mut state, ctrl_a, 1), StatusStep::Redraw);
    assert!(!state.animations);
}

#[test]
fn applying_the_active_skin_changes_nothing() {
    let skins = [entry("synthwave", vec![]), entry("mine", vec![])];
    let context = StatusContext {
        launcher_dir: Path::new("/x"),
        active_skin: "mine",
        skin_issues: &[],
    };
    assert_eq!(pick_new_skin(&skins, 1, &context), None);
    assert_eq!(
        pick_new_skin(&skins, 0, &context),
        Some("synthwave".to_string())
    );
    assert_eq!(pick_new_skin(&skins, 5, &context), None);
}

#[test]
fn backdrop_rows_are_dimmed_through_resets() {
    let rows = ["a\x1b[0mb".to_string()];
    assert_eq!(
        dim_rows(&rows),
        vec!["\x1b[2ma\x1b[0m\x1b[2mb\x1b[0m".to_string()]
    );
}

#[test]
fn menu_skins_add_a_missing_active_skin_with_its_issues() {
    let launcher = tempfile::tempdir().unwrap();
    let issue = SkinIssue {
        path: "skin".to_string(),
        message: "no skin named `mine` was found".to_string(),
    };
    let context = StatusContext {
        launcher_dir: launcher.path(),
        active_skin: "mine",
        skin_issues: std::slice::from_ref(&issue),
    };
    let skins = list_menu_skins(&context);
    assert_eq!(skins.len(), 2);
    assert!(skins[0].builtin);
    assert_eq!(skins[1].name, "mine");
    assert_eq!(skins[1].issues, vec![issue]);
}

#[test]
fn menu_skins_do_not_repeat_an_installed_active_skin() {
    let launcher = tempfile::tempdir().unwrap();
    let folder = launcher.path().join("skins").join("mine");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("skin.toml"), "author = \"Me\"").unwrap();
    let context = StatusContext {
        launcher_dir: launcher.path(),
        active_skin: "mine",
        skin_issues: &[],
    };
    let names: Vec<String> = list_menu_skins(&context)
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["synthwave", "mine"]);
}

#[test]
fn overriding_skin_is_marked_in_the_menu() {
    let caps = caps_with(&[]);
    let mut overriding = entry("synthwave", Vec::new());
    overriding.builtin = false;
    let text = menu_text(&caps, (100, 40), &[overriding], 0);
    assert!(text.contains("(overrides built-in)"), "{text}");
}
