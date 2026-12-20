use crossterm::event::KeyCode;

use super::doc::{read_value, save_doc, save_doc_within, set_value};
use super::keys::{EditorStep, handle_editor_key};
use super::layers::{add_layer, set_layer_value};
use super::run::route_key;
use super::sections::SCENE_SECTION;
use super::start::{StartingPoint, open_doc};
use super::state::Pane;
use super::view_tests::{ctrl, draw, key, new_state, open_test_doc};
use crate::skin::{list_fields, list_layer_fields};

const LONG_PATH: &str = "C:\\Users\\someone\\Pictures\\a very long folder name\\deeper\\TAILEND";

fn last_line(frame: &str) -> &str {
    frame.lines().last().unwrap_or("")
}

#[test]
fn the_png_path_tail_and_cursor_show_at_every_wide_size() {
    let doc = open_test_doc();
    for columns in [120, 140, 170] {
        let mut state = new_state();
        state.import_path = Some(LONG_PATH.to_string());
        let frame = draw(&state, &doc, (columns, 30), true);
        assert!(frame.contains("TAILEND_"), "{columns}\n{frame}");
    }
}

#[test]
fn a_typed_value_tail_and_cursor_show_at_120_columns() {
    let doc = open_test_doc();
    let mut state = new_state();
    state.input = Some(format!("{LONG_PATH}{LONG_PATH}"));
    let frame = draw(&state, &doc, (120, 30), false);
    assert!(frame.contains("TAILEND_"), "{frame}");
}

#[test]
fn the_save_and_close_hints_fit_at_100_columns() {
    let doc = open_test_doc();
    let mut fields = new_state();
    fields.pane = Pane::Fields;
    let mut layers = new_state();
    layers.section = SCENE_SECTION;
    for state in [&fields, &layers] {
        let frame = draw(state, &doc, (100, 30), true);
        let hints = last_line(&frame);
        assert!(hints.contains("Ctrl+S save"), "{hints}");
        assert!(hints.contains("Esc close"), "{hints}");
    }
}

#[test]
fn too_small_with_unsaved_changes_says_what_to_do() {
    let mut doc = open_test_doc();
    let state = new_state();
    let clean = draw(&state, &doc, (80, 20), true);
    assert!(!clean.contains("Unsaved"), "{clean}");
    doc.is_dirty = true;
    let frame = draw(&state, &doc, (80, 20), true);
    assert!(frame.contains("Unsaved changes"), "{frame}");
    assert!(frame.contains("bigger"), "{frame}");
}

#[test]
fn the_leave_prompt_is_reachable_after_the_window_grows_back() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    doc.is_dirty = true;
    assert_eq!(
        route_key(&mut state, &mut doc, key(KeyCode::Esc), true),
        EditorStep::Stay
    );
    assert_eq!(
        route_key(&mut state, &mut doc, key(KeyCode::Esc), false),
        EditorStep::Redraw
    );
    assert!(state.leave_prompt.is_some());
}

#[test]
fn keys_do_not_edit_hidden_fields_when_only_the_preview_shows() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    state.columns = 100;
    state.is_preview_open = true;
    state.pane = Pane::Fields;
    let before = doc.clone();
    for code in [
        KeyCode::Down,
        KeyCode::Enter,
        KeyCode::Char('x'),
        KeyCode::Right,
    ] {
        handle_editor_key(&mut state, &mut doc, key(code));
    }
    assert_eq!(doc, before);
    assert_eq!(state.field, 0);
    assert!(state.input.is_none());
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('p')));
    assert!(!state.is_preview_open);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Down));
    assert_eq!(state.field, 1);
}

#[test]
fn setting_the_same_value_again_keeps_the_doc_clean() {
    let mut doc = open_test_doc();
    let field = *list_fields()
        .iter()
        .find(|field| field.path == "colors.accent")
        .unwrap();
    let current = read_value(&doc, field.path).unwrap();
    set_value(&mut doc, &field, current.as_str().unwrap()).unwrap();
    assert!(!doc.is_dirty);
    set_value(&mut doc, &field, "#010203").unwrap();
    assert!(doc.is_dirty);
}

#[test]
fn setting_the_same_layer_value_again_keeps_the_doc_clean() {
    let mut doc = open_test_doc();
    add_layer(&mut doc, "stars", 0).unwrap();
    doc.is_dirty = false;
    let field = *list_layer_fields("stars")
        .iter()
        .find(|field| field.path == "density")
        .unwrap();
    let current = read_value(&doc, "layers.0.density").unwrap();
    set_layer_value(&mut doc, 0, &field, &current.to_string()).unwrap();
    assert!(!doc.is_dirty);
    set_layer_value(&mut doc, 0, &field, "2").unwrap();
    assert!(doc.is_dirty);
}

#[test]
fn ctrl_c_leaves_like_escape() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, ctrl('c')),
        EditorStep::Close
    );
    doc.is_dirty = true;
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, ctrl('c')),
        EditorStep::Redraw
    );
    assert!(state.leave_prompt.is_some());
}

#[test]
fn saving_never_overwrites_a_skin_made_in_the_meantime() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_doc(StartingPoint::Blank, "mine", launcher.path(), "synthwave").unwrap();
    let skins = launcher.path().join("skins");
    std::fs::create_dir_all(&skins).unwrap();
    std::fs::write(skins.join("mine.cclskin"), b"someone else").unwrap();
    let error = save_doc(&mut doc, launcher.path()).unwrap_err();
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        std::fs::read(skins.join("mine.cclskin")).unwrap(),
        b"someone else"
    );
}

#[test]
fn saving_again_replaces_the_file_this_session_made() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_doc(StartingPoint::Blank, "mine", launcher.path(), "synthwave").unwrap();
    save_doc(&mut doc, launcher.path()).unwrap();
    assert!(save_doc(&mut doc, launcher.path()).is_ok());
}

#[test]
fn save_failures_read_without_colons() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_doc(StartingPoint::Blank, "mine", launcher.path(), "synthwave").unwrap();
    let too_big = save_doc_within(&mut doc, launcher.path(), 1).unwrap_err();
    assert!(!too_big.contains(": "), "{too_big}");
    std::fs::write(launcher.path().join("skins"), b"a file").unwrap();
    let blocked = save_doc(&mut doc, launcher.path()).unwrap_err();
    assert!(!blocked.contains(": "), "{blocked}");
}
