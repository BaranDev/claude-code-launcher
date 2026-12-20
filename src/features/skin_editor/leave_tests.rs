use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::doc::EditorDoc;
use super::keys::handle_editor_key;
use super::leave_prompt::LeaveTarget;
use super::run::{route_key, save_and_report};
use super::start::{StartingPoint, open_doc};
use super::state::{EditorExit, EditorState, EditorStep, Pane};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn open_test_doc(launcher: &std::path::Path) -> EditorDoc {
    open_doc(StartingPoint::Blank, "mine", launcher, "synthwave").unwrap()
}

fn new_state() -> EditorState {
    EditorState::new(tempfile::tempdir().unwrap().keep())
}

fn saved_file(launcher: &std::path::Path) -> std::path::PathBuf {
    launcher.join("skins").join("mine.cclskin")
}

#[test]
fn esc_closes_input_then_asks() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    doc.is_dirty = true;
    let mut state = new_state();
    state.pane = Pane::Fields;
    state.input = Some("x".to_string());
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Redraw
    );
    assert_eq!(state.input, None);
    assert_eq!(state.leave_prompt, None);
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Redraw
    );
    assert_eq!(state.leave_prompt, Some(LeaveTarget::Close));
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Redraw
    );
    assert_eq!(state.leave_prompt, None);
}

#[test]
fn a_clean_doc_closes_without_asking() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    let mut state = new_state();
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Close
    );
}

#[test]
fn discard_leaves_no_file() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    doc.is_dirty = true;
    let mut state = new_state();
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc));
    let step = handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('d')));
    assert_eq!(step, EditorStep::Close);
    assert!(!saved_file(launcher.path()).exists());
    assert!(!launcher.path().join("skins").exists());
}

#[test]
fn save_from_the_prompt_writes_and_exits_saved() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    doc.is_dirty = true;
    let mut state = new_state();
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc));
    let step = handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('s')));
    assert_eq!(step, EditorStep::Save);
    let exit = save_and_report(&mut state, &mut doc, launcher.path());
    assert_eq!(exit, Some(EditorExit::Saved("mine".to_string())));
    assert!(saved_file(launcher.path()).is_file());
}

#[test]
fn ask_claude_with_changes_asks_first() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    doc.is_dirty = true;
    let mut state = new_state();
    state.pane = Pane::Footer;
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert_eq!(state.leave_prompt, Some(LeaveTarget::AskClaude));
    let step = handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('d')));
    assert_eq!(step, EditorStep::AskClaude);
    assert!(!saved_file(launcher.path()).exists());
}

#[test]
fn save_then_ask_claude_exits_saved_and_asking() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    doc.is_dirty = true;
    let mut state = new_state();
    state.pane = Pane::Footer;
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('s')));
    let exit = save_and_report(&mut state, &mut doc, launcher.path());
    assert_eq!(exit, Some(EditorExit::SavedAskClaude("mine".to_string())));
}

#[test]
fn a_clean_ask_claude_goes_straight_out() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    let mut state = new_state();
    state.pane = Pane::Footer;
    let step = handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert_eq!(step, EditorStep::AskClaude);
}

#[test]
fn too_small_screen_blocks_edits_but_not_leaving() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_test_doc(launcher.path());
    let mut state = new_state();
    state.pane = Pane::Fields;
    let before = doc.clone();
    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Right] {
        let step = route_key(&mut state, &mut doc, key(code), true);
        assert_eq!(step, EditorStep::Stay, "{code:?}");
    }
    assert_eq!(doc, before);
    assert_eq!(
        route_key(&mut state, &mut doc, key(KeyCode::Esc), true),
        EditorStep::Close
    );
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(
        route_key(&mut state, &mut doc, ctrl_c, true),
        EditorStep::Close
    );
    doc.is_dirty = true;
    assert_eq!(
        route_key(&mut state, &mut doc, key(KeyCode::Esc), true),
        EditorStep::Stay
    );
    assert_eq!(state.leave_prompt, None);
    assert_ne!(
        route_key(&mut state, &mut doc, key(KeyCode::Esc), false),
        EditorStep::Stay
    );
}
