use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::features::panel::StatusContext;
use crate::settings::switches::SWITCHES;
use crate::skin::{SkinEntry, SkinIssue, builtin_skin};
use crate::term::{ColorMode, Painter};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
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

fn entry(name: &str) -> SkinEntry {
    SkinEntry {
        name: name.to_string(),
        author: "someone".to_string(),
        builtin: name == "synthwave",
        issues: Vec::new(),
    }
}

fn skins() -> Vec<SkinEntry> {
    vec![entry("synthwave"), entry("mine")]
}

fn panel_text(
    settings: &Settings,
    unicode: bool,
    message: Option<&str>,
    size: (usize, usize),
    selected: usize,
) -> String {
    let painter = Painter::new(ColorMode::TrueColor, unicode);
    let colors = builtin_skin().colors;
    let skins = skins();
    let input = SettingsInput {
        skins: &skins,
        settings,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message,
    };
    place_settings_box(&input, size, selected)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Rig {
    dir: tempfile::TempDir,
    state: SettingsState,
    settings: Settings,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            dir: tempfile::tempdir().unwrap(),
            state: SettingsState::default(),
            settings: Settings::default(),
        }
    }

    fn press(&mut self, event: KeyEvent) -> SettingsStep {
        handle_settings_key(
            &mut self.state,
            &mut self.settings,
            self.dir.path(),
            event,
            2,
        )
    }

    fn saved_animations(&self) -> bool {
        let claude = tempfile::tempdir().unwrap();
        Settings::load(self.dir.path(), claude.path()).animations
    }
}

#[test]
fn enter_space_left_right_flip_a_switch_and_save() {
    let mut rig = Rig::new();
    for code in [
        KeyCode::Enter,
        KeyCode::Char(' '),
        KeyCode::Left,
        KeyCode::Right,
    ] {
        let before = rig.settings.animations;
        assert_eq!(rig.press(key(code)), SettingsStep::Redraw, "{code:?}");
        assert_ne!(rig.settings.animations, before, "{code:?}");
        assert_eq!(rig.saved_animations(), rig.settings.animations, "{code:?}");
    }
}

#[test]
fn up_down_skip_headings() {
    let mut rig = Rig::new();
    let switch_count = SWITCHES.len();
    for _ in 0..switch_count {
        rig.press(key(KeyCode::Down));
    }
    assert_eq!(rig.state.selected, switch_count);
    let skin_row = pointer_row(&rig);
    assert!(skin_row.contains("synthwave"), "{skin_row}");
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, switch_count - 1);
    assert!(pointer_row(&rig).contains("Tab status"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Animations"));
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, switch_count + 1);
    assert!(pointer_row(&rig).contains("mine"));
}

fn pointer_row(rig: &Rig) -> String {
    panel_text(&rig.settings, true, None, (100, 30), rig.state.selected)
        .lines()
        .find(|line| line.contains('▸'))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn enter_on_skin_activates_it() {
    let mut rig = Rig::new();
    rig.state.selected = SWITCHES.len() + 1;
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Apply(1));
    assert!(rig.settings.animations);
    assert_eq!(rig.press(key(KeyCode::Char(' '))), SettingsStep::Stay);
}

#[test]
fn esc_and_ctrl_o_close() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Close);
    assert_eq!(rig.press(ctrl('o')), SettingsStep::Close);
    assert_eq!(rig.press(ctrl('c')), SettingsStep::Close);
    assert_eq!(rig.press(key(KeyCode::F(1))), SettingsStep::Stay);
}

#[test]
fn ctrl_a_still_flips_animations() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(ctrl('a')), SettingsStep::Redraw);
    assert!(!rig.settings.animations);
}

#[test]
fn switch_rows_show_state_and_hint() {
    let mut settings = Settings::default();
    let on = panel_text(&settings, true, None, (100, 30), 0);
    assert!(on.contains("● on"), "{on}");
    assert!(on.contains("intro, outro and the sun"), "{on}");
    assert!(on.contains("Skins"), "{on}");
    settings.animations = false;
    let off = panel_text(&settings, true, None, (100, 30), 0);
    assert!(off.contains("○ off"), "{off}");
}

#[test]
fn ascii_mode_uses_brackets() {
    let mut settings = Settings::default();
    let on = panel_text(&settings, false, None, (100, 30), 0);
    assert!(on.contains("[x] on"), "{on}");
    assert!(on.is_ascii());
    settings.animations = false;
    let off = panel_text(&settings, false, None, (100, 30), 0);
    assert!(off.contains("[ ] off"), "{off}");
}

#[test]
fn save_failure_shows_message() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let mut state = SettingsState::default();
    let mut settings = Settings::default();
    handle_settings_key(&mut state, &mut settings, &blocked, key(KeyCode::Enter), 2);
    let message = state.message.clone().unwrap();
    assert!(message.starts_with("claude-launcher: could not save settings to "));
    let text = panel_text(&settings, true, Some(&message), (160, 30), 0);
    assert!(text.contains("could not save settings"), "{text}");
}

#[test]
fn renders_every_size_without_panic() {
    let skins = skins();
    let colors = builtin_skin().colors;
    for unicode in [true, false] {
        let painter = Painter::new(ColorMode::TrueColor, unicode);
        let settings = Settings::default();
        let message = "claude-launcher: could not save settings to /x/settings.toml: denied";
        let input = SettingsInput {
            skins: &skins,
            settings: &settings,
            active_skin: "synthwave",
            colors: &colors,
            painter: &painter,
            message: Some(message),
        };
        for width in 1..=120 {
            for height in 1..=40 {
                for selected in [0, SWITCHES.len(), SWITCHES.len() + skins.len() + 3] {
                    let placed = place_settings_box(&input, (width, height), selected);
                    assert!(placed.rows.len() <= height);
                    assert!(placed.top + placed.rows.len() <= height.max(1));
                }
            }
        }
    }
}

#[test]
fn applying_the_active_skin_changes_nothing() {
    let skins = [entry("synthwave"), entry("mine")];
    assert_eq!(pick_new_skin(&skins, 1, "mine"), None);
    assert_eq!(
        pick_new_skin(&skins, 0, "mine"),
        Some("synthwave".to_string())
    );
    assert_eq!(pick_new_skin(&skins, 5, "mine"), None);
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
fn skin_rows_show_active_issues_and_override() {
    let broken = SkinEntry {
        issues: vec![SkinIssue {
            path: "layer".to_string(),
            message: "logo.png missing".to_string(),
        }],
        ..entry("broken")
    };
    let overriding = SkinEntry {
        builtin: false,
        ..entry("synthwave")
    };
    let painter = Painter::new(ColorMode::TrueColor, true);
    let colors = builtin_skin().colors;
    let settings = Settings::default();
    let skins = [overriding, broken];
    let input = SettingsInput {
        skins: &skins,
        settings: &settings,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message: None,
    };
    let text = place_settings_box(&input, (100, 40), 0)
        .rows
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("active"), "{text}");
    assert!(text.contains("(overrides built-in)"), "{text}");
    assert!(text.contains("logo.png missing"), "{text}");
}
