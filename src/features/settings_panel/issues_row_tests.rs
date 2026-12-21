use std::fs;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::setup_rows::{SetupModel, SetupRow};
use super::{SettingsInput, SettingsState, SettingsStep, handle_settings_key, place_settings_box};
use crate::log::find_log_path;
use crate::settings::Settings;
use crate::setup::env::SetupEnv;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn env_in(root: &Path) -> SetupEnv {
    let exe = root.join("claude-launcher");
    fs::write(&exe, "binary").unwrap();
    SetupEnv {
        is_windows: false,
        home: root.join("home"),
        local_app_data: None,
        search_path: std::ffi::OsString::new(),
        launcher_dir: root.join("launcher"),
        claude_dir: root.join("home").join(".claude"),
        current_exe: Some(exe),
        add_to_path: Box::new(|_| Ok(())),
    }
}

fn select_and_press(
    root: &Path,
    row: SetupRow,
    code: KeyCode,
) -> (SettingsStep, Settings, SettingsState) {
    let mut settings = Settings::default();
    let mut model = SetupModel::open(env_in(root), &settings, false);
    let selected = model
        .list_panel_rows()
        .iter()
        .position(|each| *each == row)
        .unwrap();
    let mut state = SettingsState {
        selected,
        ..SettingsState::default()
    };
    let step = handle_settings_key(&mut state, &mut settings, &mut model, key(code), 2);
    (step, settings, state)
}

fn rendered_panel(model: &SetupModel) -> Vec<String> {
    let settings = Settings::default();
    let colors = builtin_skin().colors;
    let painter = Painter::new(ColorMode::TrueColor, true);
    let input = SettingsInput {
        skins: &[],
        settings: &settings,
        model,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message: None,
        new_skin: None,
    };
    place_settings_box(&input, (100, 120), 0).rows
}

#[test]
fn the_issues_row_is_last_under_its_own_issues_heading() {
    let root = tempfile::tempdir().unwrap();
    let model = SetupModel::open(env_in(root.path()), &Settings::default(), false);
    assert_eq!(model.list_panel_rows().last(), Some(&SetupRow::ReportIssue));
    assert_eq!(
        model.find_row_label(SetupRow::ReportIssue),
        "Report a bug or request a feature"
    );
    let rows = rendered_panel(&model);
    let heading = rows.iter().position(|row| row.contains("Issues")).unwrap();
    let label = rows
        .iter()
        .position(|row| row.contains("Report a bug or request a feature"))
        .unwrap();
    let updates = rows.iter().position(|row| row.contains("Updates")).unwrap();
    assert!(updates < heading, "{rows:?}");
    assert_eq!(label, heading + 1, "{rows:?}");
}

#[test]
fn enter_on_the_issues_row_opens_the_issues_menu() {
    let root = tempfile::tempdir().unwrap();
    let (step, _, _) = select_and_press(root.path(), SetupRow::ReportIssue, KeyCode::Enter);
    assert_eq!(step, SettingsStep::OpenIssues);
}

#[test]
fn a_setting_change_is_logged_as_row_and_value_only() {
    let root = tempfile::tempdir().unwrap();
    let (step, settings, _) = select_and_press(root.path(), SetupRow::ChatsPerPage, KeyCode::Right);
    assert_eq!(step, SettingsStep::Redraw);
    assert_eq!(settings.page_size, 75);
    let text = fs::read_to_string(find_log_path(&root.path().join("launcher"))).unwrap();
    assert!(text.ends_with(" settings chats_per_page=75\n"), "{text}");
}
