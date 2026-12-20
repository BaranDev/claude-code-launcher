use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::doc::{EditorDoc, read_value};
use super::keys::{EditorStep, handle_editor_key};
use super::rows::{Row, find_selected_row};
use super::sections::list_sections;
use super::start::{StartingPoint, open_doc};
use super::state::{EditorState, Pane};
use super::view::render_editor;
use crate::skin::{Colors, list_fields};
use crate::term::{ColorMode, Painter};

const FOOTER_TEXT: &str = "Looks too complex? Have Claude create a Claude Launcher skin for you.";

pub(super) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

pub(super) fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn strip_escapes(line: &str) -> String {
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

pub(super) fn open_test_doc() -> EditorDoc {
    let launcher = tempfile::tempdir().unwrap();
    open_doc(
        StartingPoint::Builtin("synthwave".to_string()),
        "mine",
        launcher.path(),
        "synthwave",
    )
    .unwrap()
}

pub(super) fn new_state() -> EditorState {
    EditorState::new(tempfile::tempdir().unwrap().keep())
}

pub(super) fn draw(
    state: &EditorState,
    doc: &EditorDoc,
    size: (u16, u16),
    unicode: bool,
) -> String {
    let painter = Painter::new(ColorMode::TrueColor, unicode);
    let rows = render_editor(state, doc, size, &Colors::default(), &painter);
    rows.iter()
        .map(|row| strip_escapes(row))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn renders_sections_fields_and_footer() {
    let doc = open_test_doc();
    let state = new_state();
    for unicode in [true, false] {
        let frame = draw(&state, &doc, (140, 40), unicode);
        for name in list_sections().iter().map(|section| section.name) {
            assert!(frame.contains(name), "{name} missing:\n{frame}");
        }
        assert!(frame.contains("Background"), "{frame}");
        assert!(frame.contains('#'), "{frame}");
        assert!(frame.contains(FOOTER_TEXT), "{frame}");
        assert!(frame.contains("Ctrl+S"), "{frame}");
        assert!(unicode || frame.is_ascii(), "{frame}");
    }
}

#[test]
fn preview_pane_only_at_120_columns() {
    let doc = open_test_doc();
    let mut state = new_state();
    assert!(draw(&state, &doc, (120, 40), true).contains("Preview"));
    assert!(!draw(&state, &doc, (119, 40), true).contains("Preview"));
    state.is_preview_open = true;
    assert!(draw(&state, &doc, (119, 40), true).contains("Preview"));
}

#[test]
fn too_small_keeps_the_doc() {
    let mut doc = open_test_doc();
    let before = doc.clone();
    let state = new_state();
    let frame = draw(&state, &doc, (90, 40), true);
    assert!(
        frame.contains("terminal too small for the skin editor"),
        "{frame}"
    );
    assert!(!frame.contains("Background"), "{frame}");
    let mut state = new_state();
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Down));
    assert_eq!(doc, before);
}

#[test]
fn navigation_and_number_steps() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    assert_eq!(state.pane, Pane::Sections);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Down));
    assert_eq!(state.section, 1);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Up));
    assert_eq!(state.section, 0);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Right));
    assert_eq!(state.pane, Pane::Fields);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Down));
    assert_eq!(state.field, 1);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Left));
    assert_eq!(state.pane, Pane::Sections);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Tab));
    assert_eq!(state.pane, Pane::Fields);
    handle_editor_key(
        &mut state,
        &mut doc,
        KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
    );
    assert_eq!(state.pane, Pane::Sections);

    state.section = 3;
    state.field = 0;
    state.pane = Pane::Fields;
    let before = read_value(&doc, "scene.horizon")
        .and_then(|value| value.as_float())
        .unwrap();
    let step = handle_editor_key(&mut state, &mut doc, key(KeyCode::Right));
    assert_eq!(step, EditorStep::Redraw);
    assert_eq!(state.pane, Pane::Fields);
    let after = read_value(&doc, "scene.horizon")
        .and_then(|value| value.as_float())
        .unwrap();
    assert!((after - before - 0.01).abs() < 1e-6, "{before} {after}");
    assert!(doc.is_dirty);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Left));
    let back = read_value(&doc, "scene.horizon")
        .and_then(|value| value.as_float())
        .unwrap();
    assert!((back - before).abs() < 1e-6, "{before} {back}");

    state.section = 0;
    state.field = 0;
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert!(state.input.is_some());
    state.input = Some("#010203".to_string());
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert!(state.input.is_none());
    let background = read_value(&doc, "colors.background").unwrap();
    assert_eq!(background.as_str(), Some("#010203"));
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, ctrl('s')),
        EditorStep::Save
    );
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Redraw
    );
    assert!(state.leave_prompt.is_some());
}

#[test]
fn footer_enter_asks_claude() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Tab));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Tab));
    assert_eq!(state.pane, Pane::Footer);
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter)),
        EditorStep::AskClaude
    );
    assert!(!doc.is_dirty);
}

#[test]
fn every_schema_field_has_one_section() {
    for field in list_fields() {
        let prefix = field.path.split('.').next().unwrap();
        let owners = list_sections()
            .iter()
            .filter(|section| section.prefixes.contains(&prefix))
            .count();
        assert_eq!(owners, 1, "{} belongs to {owners} sections", field.path);
    }
}

fn open_scene_layers() -> EditorState {
    let mut state = new_state();
    state.section = 3;
    state.pane = Pane::Fields;
    state
}

fn read_layer_count(doc: &EditorDoc) -> usize {
    doc.table["layer"].as_array().unwrap().len()
}

#[test]
fn scene_layer_keys_add_open_copy_remove_and_move() {
    let mut doc = open_test_doc();
    let mut state = open_scene_layers();
    let start = read_layer_count(&doc);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Down));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('n')));
    assert_eq!(state.new_layer_type, Some(0));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Right));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert_eq!(read_layer_count(&doc), start + 1);
    assert_eq!(doc.table["layer"][1]["type"].as_str(), Some("stars"));
    assert_eq!(state.field, 2);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Char('c')));
    assert_eq!(read_layer_count(&doc), start + 2);
    handle_editor_key(
        &mut state,
        &mut doc,
        KeyEvent::new(KeyCode::Up, KeyModifiers::ALT),
    );
    assert_eq!(state.field, 2);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Delete));
    assert_eq!(read_layer_count(&doc), start + 1);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert!(state.open_layer.is_some());
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc));
    assert!(state.open_layer.is_none());
    assert_eq!(
        handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc)),
        EditorStep::Redraw
    );
    assert!(state.leave_prompt.is_some());
}

#[test]
fn closing_a_layer_reselects_that_layer_row() {
    let mut doc = open_test_doc();
    let mut state = open_scene_layers();
    state.field = 3;
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert_eq!(state.open_layer, Some(2));
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Esc));
    let row = find_selected_row(&state, &doc).unwrap();
    assert!(matches!(row, Row::Layer(2, _)), "{row:?}");
}

#[test]
fn right_on_a_non_number_field_goes_to_the_next_pane() {
    let mut doc = open_test_doc();
    let mut state = new_state();
    state.pane = Pane::Fields;
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Right));
    assert_eq!(state.pane, Pane::Footer);
}

#[test]
fn import_errors_show_while_the_path_input_is_open() {
    let doc = open_test_doc();
    let mut state = new_state();
    state.pane = Pane::Fields;
    state.import_path = Some("missing.png".to_string());
    state.message = Some("missing.png is not a PNG picture".to_string());
    let frame = draw(&state, &doc, (140, 40), true);
    assert!(frame.contains("PNG path  missing.png_"), "{frame}");
    assert!(
        frame.contains("missing.png is not a PNG picture"),
        "{frame}"
    );
}

#[test]
fn the_leave_prompt_names_the_skin_and_the_three_answers() {
    let mut doc = open_test_doc();
    doc.is_dirty = true;
    let mut state = new_state();
    state.leave_prompt = Some(super::leave_prompt::LeaveTarget::Close);
    let frame = draw(&state, &doc, (140, 40), true);
    assert!(frame.contains("Save changes to mine?"), "{frame}");
    assert!(frame.contains("s save"), "{frame}");
    assert!(frame.contains("d discard"), "{frame}");
    assert!(frame.contains("esc keep editing"), "{frame}");
}
