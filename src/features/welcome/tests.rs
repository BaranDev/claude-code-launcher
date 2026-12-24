use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::settings_panel::setup_rows::{SetupModel, SetupRow};
use crate::features::welcome::*;
use crate::settings::{Settings, TabStatus};
use crate::setup::ccl::{find_install_dir, find_installed_exe};
use crate::setup::env::SetupEnv;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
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

struct Rig {
    root: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn launcher_dir(&self) -> std::path::PathBuf {
        self.root
            .path()
            .join("home")
            .join(".claude")
            .join("launcher")
    }

    fn env(&self, is_windows: bool) -> SetupEnv {
        let exe = self.root.path().join("claude-launcher");
        std::fs::write(&exe, "binary").unwrap();
        SetupEnv {
            is_windows,
            home: self.root.path().join("home"),
            local_app_data: Some(self.root.path().join("local")),
            search_path: std::ffi::OsString::new(),
            launcher_dir: self.launcher_dir(),
            claude_dir: self.root.path().join("home").join(".claude"),
            current_exe: Some(exe),
            add_to_path: Box::new(|_| Ok(())),
        }
    }

    fn screen(&self, is_windows: bool, settings: &Settings) -> WelcomeScreen {
        let model = SetupModel::open(self.env(is_windows), settings, true);
        WelcomeScreen::new(model, settings, vec!["synthwave".into(), "mine".into()])
    }
}

fn select(screen: &mut WelcomeScreen, row: SetupRow) {
    screen.selected = screen.rows.iter().position(|each| *each == row).unwrap();
}

fn welcome_text(screen: &WelcomeScreen, unicode: bool, size: (usize, usize)) -> String {
    let painter = Painter::new(ColorMode::TrueColor, unicode);
    let colors = builtin_skin().colors;
    let input = WelcomeInput {
        name: "Tester",
        colors: &colors,
        painter: &painter,
    };
    place_welcome_box(&input, screen, size)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_welcome_lists_the_rows_in_order_without_the_profile_off_windows() {
    let rig = Rig::new();
    let windows = rig.screen(true, &Settings::default());
    assert_eq!(
        windows.rows,
        [
            SetupRow::Ccl,
            SetupRow::Profile,
            SetupRow::TabStatus,
            SetupRow::Animations,
            SetupRow::Skin
        ]
    );
    let unix = rig.screen(false, &Settings::default());
    assert_eq!(unix.rows.len(), 4);
    assert!(!unix.rows.contains(&SetupRow::Profile));
}

#[test]
fn first_run_defaults_follow_the_spec() {
    let rig = Rig::new();
    let settings = Settings {
        animations: false,
        skin: "mine".to_string(),
        ..Settings::default()
    };
    let screen = rig.screen(true, &settings);
    assert!(screen.model.wanted.ccl_on);
    assert!(screen.model.wanted.profile_on);
    assert_eq!(screen.model.wanted.tab_status, TabStatus::Launcher);
    assert!(!screen.is_animated);
    assert_eq!(screen.skins[screen.skin_index], "mine");
}

#[test]
fn up_and_down_move_and_wrap() {
    let rig = Rig::new();
    let mut screen = rig.screen(false, &Settings::default());
    assert_eq!(
        handle_welcome_key(&mut screen, key(KeyCode::Up)),
        WelcomeStep::Redraw
    );
    assert_eq!(screen.selected, 3);
    handle_welcome_key(&mut screen, key(KeyCode::Down));
    assert_eq!(screen.selected, 0);
}

#[test]
fn space_and_arrows_change_rows_and_enter_and_esc_finish() {
    let rig = Rig::new();
    let mut screen = rig.screen(false, &Settings::default());
    assert!(screen.model.wanted.ccl_on);
    assert_eq!(
        handle_welcome_key(&mut screen, key(KeyCode::Char(' '))),
        WelcomeStep::Redraw
    );
    assert!(!screen.model.wanted.ccl_on);
    handle_welcome_key(&mut screen, key(KeyCode::Right));
    assert!(screen.model.wanted.ccl_on);
    handle_welcome_key(&mut screen, key(KeyCode::Down));
    handle_welcome_key(&mut screen, key(KeyCode::Right));
    assert_eq!(screen.model.wanted.tab_status, TabStatus::Everywhere);
    handle_welcome_key(&mut screen, key(KeyCode::Left));
    assert_eq!(screen.model.wanted.tab_status, TabStatus::Launcher);
    assert_eq!(
        handle_welcome_key(&mut screen, key(KeyCode::Enter)),
        WelcomeStep::Start
    );
    assert_eq!(
        handle_welcome_key(&mut screen, key(KeyCode::Esc)),
        WelcomeStep::Skip
    );
}

#[test]
fn animations_and_skin_rows_change_in_place() {
    let rig = Rig::new();
    let mut screen = rig.screen(false, &Settings::default());
    screen.selected = 2;
    handle_welcome_key(&mut screen, key(KeyCode::Char(' ')));
    assert!(!screen.is_animated);
    screen.selected = 3;
    handle_welcome_key(&mut screen, key(KeyCode::Right));
    assert_eq!(screen.skins[screen.skin_index], "mine");
    handle_welcome_key(&mut screen, key(KeyCode::Right));
    assert_eq!(screen.skins[screen.skin_index], "synthwave");
    handle_welcome_key(&mut screen, key(KeyCode::Left));
    assert_eq!(screen.skins[screen.skin_index], "mine");
}

#[test]
fn a_locked_ccl_row_does_not_change() {
    let rig = Rig::new();
    let other = rig.root.path().join("npm");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("ccl"), "x").unwrap();
    let mut env = rig.env(false);
    env.search_path = std::env::join_paths([other]).unwrap();
    let model = SetupModel::open(env, &Settings::default(), true);
    let mut screen = WelcomeScreen::new(model, &Settings::default(), vec!["synthwave".into()]);
    assert_eq!(
        handle_welcome_key(&mut screen, key(KeyCode::Char(' '))),
        WelcomeStep::Stay
    );
    let text = welcome_text(&screen, true, (100, 40));
    assert!(text.contains("npm"), "{text}");
}

#[test]
fn a_long_locked_ccl_path_keeps_its_end_visible() {
    let rig = Rig::new();
    let other = rig.root.path().join("a".repeat(60)).join("npm");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("ccl"), "x").unwrap();
    let mut env = rig.env(false);
    env.search_path = std::env::join_paths([&other]).unwrap();
    let model = SetupModel::open(env, &Settings::default(), true);
    let screen = WelcomeScreen::new(model, &Settings::default(), vec!["synthwave".into()]);
    let text = welcome_text(&screen, true, (100, 40));
    assert!(text.contains("npm"), "{text}");
}

#[test]
fn enter_applies_the_choices_and_marks_the_welcome_done() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut screen = rig.screen(cfg!(windows), &settings);
    if cfg!(windows) {
        select(&mut screen, SetupRow::Profile);
        handle_welcome_key(&mut screen, key(KeyCode::Char(' ')));
    }
    select(&mut screen, SetupRow::Animations);
    handle_welcome_key(&mut screen, key(KeyCode::Char(' ')));
    select(&mut screen, SetupRow::Skin);
    handle_welcome_key(&mut screen, key(KeyCode::Right));
    assert!(finish_welcome(&mut screen, &mut settings));
    assert!(settings.welcome_done);
    assert_eq!(settings.last_run_version, env!("CARGO_PKG_VERSION"));
    assert!(!settings.animations);
    assert_eq!(settings.skin, "mine");
    let claude = rig.root.path().join("home").join(".claude");
    let saved = Settings::load(&rig.launcher_dir(), &claude);
    assert!(saved.welcome_done);
    assert_eq!(saved.skin, "mine");
    let install = find_install_dir(
        cfg!(windows),
        &rig.root.path().join("home"),
        Some(&rig.root.path().join("local")),
    );
    assert!(find_installed_exe(&install, cfg!(windows)).is_some());
}

#[test]
fn a_failed_row_keeps_the_welcome_open_with_the_reason_under_the_row() {
    let rig = Rig::new();
    let install = find_install_dir(
        cfg!(windows),
        &rig.root.path().join("home"),
        Some(&rig.root.path().join("local")),
    );
    let blocked = install.parent().unwrap();
    std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    std::fs::write(blocked, "a file").unwrap();
    let mut settings = Settings::default();
    let mut screen = rig.screen(cfg!(windows), &settings);
    assert!(!finish_welcome(&mut screen, &mut settings));
    assert!(!settings.welcome_done);
    let text = welcome_text(&screen, true, (100, 40));
    assert!(text.contains("could not"), "{text}");
}

#[test]
fn esc_applies_nothing_but_marks_the_welcome_done() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let screen = rig.screen(false, &settings);
    skip_welcome(&screen, &mut settings);
    assert!(settings.welcome_done);
    assert_eq!(settings.last_run_version, env!("CARGO_PKG_VERSION"));
    assert!(settings.animations);
    let bin = rig.root.path().join("home").join(".local").join("bin");
    assert!(!bin.join("claude-launcher").exists());
    let claude = rig.root.path().join("home").join(".claude");
    assert!(Settings::load(&rig.launcher_dir(), &claude).welcome_done);
}

#[test]
fn the_screen_greets_by_name_and_shows_headings_and_the_exact_footer() {
    let rig = Rig::new();
    let screen = rig.screen(true, &Settings::default());
    let text = welcome_text(&screen, true, (100, 40));
    assert!(text.contains("Welcome to Claude Launcher"), "{text}");
    assert!(
        text.contains("Hi Tester. A few choices before your first chat."),
        "{text}"
    );
    assert!(
        text.contains("You can change any of them later with Ctrl+O."),
        "{text}"
    );
    assert!(text.contains("THIS COMPUTER"), "{text}");
    assert!(text.contains("LOOK"), "{text}");
    assert!(
        text.contains("Open by typing ccl or claude-launcher"),
        "{text}"
    );
    assert!(text.contains("Show in the Windows Terminal menu"), "{text}");
    assert!(text.contains("Show on the tab when Claude waits"), "{text}");
    assert!(text.contains("Type ccl in any terminal"), "{text}");
    assert!(text.contains("launcher chats"), "{text}");
    assert!(
        text.contains(" ↑↓  move    Space  change    Enter  start    Esc  skip"),
        "{text}"
    );
    let plain = welcome_text(&screen, false, (100, 40));
    assert!(plain.is_ascii(), "{plain}");
    assert!(
        plain.contains("[Up/Down] move   [Space] change   [Enter] start   [Esc] skip"),
        "{plain}"
    );
}

#[test]
fn the_unix_screen_has_no_terminal_profile_row() {
    let rig = Rig::new();
    let screen = rig.screen(false, &Settings::default());
    let text = welcome_text(&screen, true, (100, 40));
    assert!(
        !text.contains("Show in the Windows Terminal menu"),
        "{text}"
    );
}

#[test]
fn renders_every_size_without_panic() {
    let rig = Rig::new();
    let screen = rig.screen(true, &Settings::default());
    let colors = builtin_skin().colors;
    for unicode in [true, false] {
        let painter = Painter::new(ColorMode::TrueColor, unicode);
        let input = WelcomeInput {
            name: "Tester",
            colors: &colors,
            painter: &painter,
        };
        for width in 1..=100 {
            for height in 1..=30 {
                let placed = place_welcome_box(&input, &screen, (width, height));
                assert!(placed.rows.len() <= height);
            }
        }
    }
}

#[test]
fn a_failed_save_on_esc_gives_the_warning() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut screen = rig.screen(false, &settings);
    let blocked = rig.root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    screen.model.env.launcher_dir = blocked;
    let warning = skip_welcome(&screen, &mut settings).unwrap();
    assert!(
        warning.starts_with("claude-launcher: could not save settings to "),
        "{warning}"
    );
    assert!(skip_welcome(&rig.screen(false, &settings), &mut settings).is_none());
}

#[test]
fn a_failure_line_stays_ascii_without_unicode() {
    let rig = Rig::new();
    let install = find_install_dir(
        cfg!(windows),
        &rig.root.path().join("home"),
        Some(&rig.root.path().join("local")),
    );
    let blocked = install.parent().unwrap();
    std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    std::fs::write(blocked, "a file").unwrap();
    let mut settings = Settings::default();
    let mut screen = rig.screen(cfg!(windows), &settings);
    assert!(!finish_welcome(&mut screen, &mut settings));
    let plain = welcome_text(&screen, false, (100, 40));
    assert!(plain.is_ascii(), "{plain}");
    assert!(plain.contains("x could not"), "{plain}");
}

#[test]
fn footer_uses_the_skin_arrows_in_unicode_only() {
    let skin = crate::skin::parse_skin("[glyphs]\nup = \"^\"\ndown = \"v\"\n", None).0;
    let unicode = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
    assert!(find_footer_text(&unicode).starts_with("^v move"));
    let ascii = Painter::new(ColorMode::TrueColor, false).with_glyphs(&skin.glyphs);
    assert!(find_footer_text(&ascii).starts_with("Up/Down move"));
}
