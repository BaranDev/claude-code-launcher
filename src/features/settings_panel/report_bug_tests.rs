use std::fs;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::report_bug::bug_report_message;
use super::setup_rows::{SetupEnv, SetupModel, SetupRow};
use super::{SettingsState, SettingsStep, handle_settings_key};
use crate::log::{display_home_path, find_log_path};
use crate::settings::Settings;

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

#[test]
fn report_a_bug_is_the_last_action_row_before_close() {
    let root = tempfile::tempdir().unwrap();
    let model = SetupModel::open(env_in(root.path()), &Settings::default(), false);
    let rows = model.list_panel_rows();
    assert_eq!(rows.last(), Some(&SetupRow::ReportBug));
    assert_eq!(model.find_row_label(SetupRow::ReportBug), "Report a bug");
}

#[test]
fn enter_on_report_a_bug_asks_for_the_bug_report() {
    let root = tempfile::tempdir().unwrap();
    let (step, _, _) = select_and_press(root.path(), SetupRow::ReportBug, KeyCode::Enter);
    assert_eq!(step, SettingsStep::ReportBug);
}

#[test]
fn the_bug_report_message_names_the_log_with_a_tilde_home() {
    let home = Path::new("/home/someone");
    let log = find_log_path(&home.join(".claude").join("launcher"));
    let shown = display_home_path(&log, Some(home));
    assert!(shown.starts_with('~'), "{shown}");
    assert_eq!(
        bug_report_message(&shown),
        format!(
            "Opened a bug report in your browser. Review the log before you submit. The full log is in {shown}"
        )
    );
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
