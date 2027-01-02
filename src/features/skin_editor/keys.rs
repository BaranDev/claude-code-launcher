use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use toml::Value;

use super::doc::{EditorDoc, read_value, set_value};
use super::import_input::{handle_import_key, open_import_input};
use super::layers::{
    add_layer, describe_layer_cap, duplicate_layer, list_layer_types, move_layer, remove_layer,
    set_layer_value,
};
use super::leave_prompt::{LeaveTarget, handle_leave_key, request_leave};
use super::rows::{Row, count_layers, find_selected_row, list_rows};
use super::sections::{SAVE_SECTION, SCENE_SECTION, list_sections};
use super::state::{EditorState, Pane};
use super::view_fields::format_input_text;
use crate::features::picker::is_control_shortcut;
use crate::skin::{Field, FieldKind};

pub use super::state::EditorStep;

fn reset_selection(state: &mut EditorState) {
    state.field = 0;
    state.open_layer = None;
    state.message = None;
}

fn move_section(state: &mut EditorState, step: isize) -> EditorStep {
    let count = list_sections().len() as isize;
    let next = state.section as isize + step;
    if next >= count {
        state.pane = Pane::Footer;
        return EditorStep::Redraw;
    }
    state.section = next.max(0) as usize;
    reset_selection(state);
    EditorStep::Redraw
}

fn move_field(state: &mut EditorState, doc: &EditorDoc, step: isize) -> EditorStep {
    let count = list_rows(state, doc).len() as isize;
    let next = state.field as isize + step;
    state.message = None;
    if next >= count {
        state.pane = Pane::Footer;
        return EditorStep::Redraw;
    }
    state.field = next.max(0) as usize;
    EditorStep::Redraw
}

fn move_up_from_footer(state: &mut EditorState, doc: &EditorDoc) -> EditorStep {
    let has_rows = !list_rows(state, doc).is_empty();
    state.pane = match (state.section == SAVE_SECTION, has_rows) {
        (false, true) => Pane::Fields,
        _ => Pane::Sections,
    };
    EditorStep::Redraw
}

fn switch_pane(state: &mut EditorState, is_forward: bool) -> EditorStep {
    state.pane = match (state.pane, is_forward) {
        (Pane::Sections, true) | (Pane::Footer, false) => Pane::Fields,
        (Pane::Fields, true) | (Pane::Sections, false) => Pane::Footer,
        (Pane::Footer, true) | (Pane::Fields, false) => Pane::Sections,
    };
    EditorStep::Redraw
}

fn read_number(doc: &EditorDoc, row: &Row) -> Option<f64> {
    match read_value(doc, &row.read_path())? {
        Value::Float(number) => Some(number),
        Value::Integer(number) => Some(number as f64),
        Value::Array(items) => items.first().and_then(|first| match first {
            Value::Float(number) => Some(*number),
            Value::Integer(number) => Some(*number as f64),
            _ => None,
        }),
        _ => None,
    }
}

fn find_step(field: &Field) -> Option<f32> {
    match field.kind {
        FieldKind::Number { step, .. } | FieldKind::NumberPair { step, .. } => Some(step),
        _ => None,
    }
}

fn build_stepped_text(doc: &EditorDoc, row: &Row, delta: f64) -> Option<String> {
    let moved = read_number(doc, row)? + delta;
    let value = read_value(doc, &row.read_path())?;
    let Value::Array(items) = value else {
        return Some(moved.to_string());
    };
    let second = items.get(1).map(|item| format_input_text(Some(item)))?;
    Some(format!("{moved}, {second}"))
}

fn apply_input(state: &mut EditorState, doc: &mut EditorDoc, row: &Row, input: &str) -> bool {
    let Some(field) = row.find_field() else {
        return false;
    };
    let outcome = match row {
        Row::LayerField(at, _) => set_layer_value(doc, *at, field, input),
        _ => set_value(doc, field, input),
    };
    state.message = outcome.clone().err();
    outcome.is_ok()
}

fn step_number(state: &mut EditorState, doc: &mut EditorDoc, row: &Row, sign: f64) -> EditorStep {
    let Some(field) = row.find_field() else {
        return EditorStep::Stay;
    };
    let Some(step) = find_step(field) else {
        return EditorStep::Stay;
    };
    let delta = sign * f64::from(step);
    let Some(text) = build_stepped_text(doc, row, delta) else {
        return EditorStep::Stay;
    };
    apply_input(state, doc, row, &text);
    EditorStep::Redraw
}

fn cycle_choice(state: &mut EditorState, doc: &mut EditorDoc, row: &Row) -> EditorStep {
    let Some(field) = row.find_field() else {
        return EditorStep::Stay;
    };
    let FieldKind::Choice(options) = field.kind else {
        return EditorStep::Stay;
    };
    let current = read_value(doc, &row.read_path());
    let current = current.as_ref().and_then(Value::as_str).unwrap_or("");
    let at = options.iter().position(|option| *option == current);
    let next = options[at.map_or(0, |index| (index + 1) % options.len())];
    apply_input(state, doc, row, next);
    EditorStep::Redraw
}

fn flip_switch(state: &mut EditorState, doc: &mut EditorDoc, row: &Row) -> EditorStep {
    let Some(field) = row.find_field() else {
        return EditorStep::Stay;
    };
    if field.kind != FieldKind::Switch {
        return EditorStep::Stay;
    }
    let is_on = read_value(doc, &row.read_path()) == Some(Value::Boolean(true));
    apply_input(state, doc, row, &(!is_on).to_string());
    EditorStep::Redraw
}

fn open_input(state: &mut EditorState, doc: &EditorDoc, row: &Row) {
    let value = read_value(doc, &row.read_path());
    state.input = Some(format_input_text(value.as_ref()));
    state.message = None;
}

fn press_enter_on_row(state: &mut EditorState, doc: &mut EditorDoc, row: Row) -> EditorStep {
    let field = match row {
        Row::Save => return EditorStep::Save,
        Row::Layer(at, _) => {
            state.open_layer = Some(at);
            state.field = 0;
            return EditorStep::Redraw;
        }
        Row::Field(field) | Row::LayerField(_, field) => field,
    };
    match field.kind {
        FieldKind::Switch => flip_switch(state, doc, &row),
        FieldKind::Choice(_) => cycle_choice(state, doc, &row),
        FieldKind::Image => {
            open_import_input(state);
            EditorStep::Redraw
        }
        _ => {
            open_input(state, doc, &row);
            EditorStep::Redraw
        }
    }
}

fn commit_input(state: &mut EditorState, doc: &mut EditorDoc) -> EditorStep {
    let (Some(input), Some(row)) = (state.input.clone(), find_selected_row(state, doc)) else {
        state.input = None;
        return EditorStep::Redraw;
    };
    if apply_input(state, doc, &row, &input) {
        state.input = None;
    }
    EditorStep::Redraw
}

fn edit_input(state: &mut EditorState, change: impl FnOnce(&mut String)) {
    if let Some(input) = state.input.as_mut() {
        change(input);
    }
}

fn handle_input_key(state: &mut EditorState, doc: &mut EditorDoc, key: KeyEvent) -> EditorStep {
    match key.code {
        KeyCode::Esc => state.input = None,
        KeyCode::Enter => return commit_input(state, doc),
        KeyCode::Backspace => edit_input(state, |input| {
            input.pop();
        }),
        KeyCode::Char(glyph) if !is_control_shortcut(&key) => {
            edit_input(state, |input| input.push(glyph))
        }
        _ => return EditorStep::Stay,
    }
    EditorStep::Redraw
}

fn pick_layer_type(state: &mut EditorState, step: isize) {
    let count = list_layer_types().len() as isize;
    let current = state.new_layer_type.unwrap_or(0) as isize;
    state.new_layer_type = Some((current + step).rem_euclid(count) as usize);
}

fn place_new_layer(state: &mut EditorState, doc: &mut EditorDoc, kind_index: usize) {
    let selected = find_layer_index(state, doc);
    let at = selected.map_or(count_layers(doc), |index| index + 1);
    let kind = list_layer_types()[kind_index];
    match add_layer(doc, kind, at) {
        Ok(()) => {
            state.field = list_rows(state, doc)
                .iter()
                .position(|row| matches!(row, Row::Layer(index, _) if *index == at))
                .unwrap_or(0);
            state.message = None;
        }
        Err(message) => state.message = Some(message),
    }
}

fn handle_layer_picker_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
) -> EditorStep {
    match key.code {
        KeyCode::Left => pick_layer_type(state, -1),
        KeyCode::Right => pick_layer_type(state, 1),
        KeyCode::Esc => state.new_layer_type = None,
        KeyCode::Enter => {
            let picked = state.new_layer_type.take().unwrap_or(0);
            place_new_layer(state, doc, picked);
        }
        _ => return EditorStep::Stay,
    }
    EditorStep::Redraw
}

fn find_layer_index(state: &EditorState, doc: &EditorDoc) -> Option<usize> {
    match find_selected_row(state, doc)? {
        Row::Layer(at, _) => Some(at),
        _ => None,
    }
}

fn is_layer_list(state: &EditorState) -> bool {
    state.section == SCENE_SECTION && state.open_layer.is_none()
}

fn refuse_layer_change(state: &mut EditorState, is_done: bool, refusal: &str) -> EditorStep {
    state.message = (!is_done).then(|| refusal.to_string());
    EditorStep::Redraw
}

fn handle_layer_command(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
) -> Option<EditorStep> {
    if !is_layer_list(state) {
        return None;
    }
    let at = find_layer_index(state, doc);
    let is_alt = key.modifiers.contains(KeyModifiers::ALT);
    let step = match (key.code, at) {
        (KeyCode::Char('n'), _) => {
            state.new_layer_type = Some(0);
            EditorStep::Redraw
        }
        (KeyCode::Char('c'), Some(at)) => {
            let is_done = duplicate_layer(doc, at);
            state.field += usize::from(is_done);
            refuse_layer_change(state, is_done, &describe_layer_cap())
        }
        (KeyCode::Delete, Some(at)) => {
            let is_done = remove_layer(doc, at);
            state.field = state
                .field
                .min(list_rows(state, doc).len().saturating_sub(1));
            refuse_layer_change(state, is_done, "There is no layer to remove")
        }
        (KeyCode::Up | KeyCode::Down, Some(at)) if is_alt => {
            let is_up = key.code == KeyCode::Up;
            let is_done = move_layer(doc, at, is_up);
            state.field = match (is_done, is_up) {
                (true, true) => state.field - 1,
                (true, false) => state.field + 1,
                (false, _) => state.field,
            };
            refuse_layer_change(state, is_done, "That layer cannot move further")
        }
        _ => return None,
    };
    Some(step)
}

fn handle_fields_key(state: &mut EditorState, doc: &mut EditorDoc, key: KeyEvent) -> EditorStep {
    let Some(row) = find_selected_row(state, doc) else {
        return handle_empty_fields_key(state, doc, key);
    };
    if let Some(step) = handle_layer_command(state, doc, key) {
        return step;
    }
    match key.code {
        KeyCode::Up => move_field(state, doc, -1),
        KeyCode::Down => move_field(state, doc, 1),
        KeyCode::Enter => press_enter_on_row(state, doc, row),
        KeyCode::Char(' ') => flip_switch(state, doc, &row),
        KeyCode::Right => step_or_go_forward(state, doc, &row, 1.0),
        KeyCode::Left => step_or_go_back(state, doc, &row),
        KeyCode::Esc => go_back_or_close(state, doc),
        _ => EditorStep::Stay,
    }
}

fn handle_empty_fields_key(state: &mut EditorState, doc: &EditorDoc, key: KeyEvent) -> EditorStep {
    match key.code {
        KeyCode::Char('n') if is_layer_list(state) => {
            state.new_layer_type = Some(0);
            EditorStep::Redraw
        }
        KeyCode::Esc => go_back_or_close(state, doc),
        KeyCode::Left | KeyCode::Up => {
            state.pane = Pane::Sections;
            EditorStep::Redraw
        }
        KeyCode::Down => {
            state.pane = Pane::Footer;
            EditorStep::Redraw
        }
        _ => EditorStep::Stay,
    }
}

fn step_or_go_forward(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    row: &Row,
    sign: f64,
) -> EditorStep {
    match row.find_field().and_then(find_step) {
        Some(_) => step_number(state, doc, row, sign),
        None => switch_pane(state, true),
    }
}

fn step_or_go_back(state: &mut EditorState, doc: &mut EditorDoc, row: &Row) -> EditorStep {
    if row.find_field().and_then(find_step).is_some() {
        return step_number(state, doc, row, -1.0);
    }
    if state.open_layer.is_some() {
        return close_layer(state, doc);
    }
    state.pane = Pane::Sections;
    EditorStep::Redraw
}

fn close_layer(state: &mut EditorState, doc: &EditorDoc) -> EditorStep {
    let at = state.open_layer.take().unwrap_or(0);
    state.field = list_rows(state, doc)
        .iter()
        .position(|row| matches!(row, Row::Layer(index, _) if *index == at))
        .unwrap_or(0);
    EditorStep::Redraw
}

fn go_back_or_close(state: &mut EditorState, doc: &EditorDoc) -> EditorStep {
    match state.open_layer.is_some() {
        true => close_layer(state, doc),
        false => request_leave(state, doc, LeaveTarget::Close),
    }
}

fn handle_sections_key(state: &mut EditorState, doc: &EditorDoc, key: KeyEvent) -> EditorStep {
    match key.code {
        KeyCode::Up => move_section(state, -1),
        KeyCode::Down => move_section(state, 1),
        KeyCode::Right => {
            state.pane = Pane::Fields;
            EditorStep::Redraw
        }
        KeyCode::Enter if state.section == SAVE_SECTION => EditorStep::Save,
        KeyCode::Enter => {
            state.pane = Pane::Fields;
            EditorStep::Redraw
        }
        KeyCode::Esc => request_leave(state, doc, LeaveTarget::Close),
        _ => EditorStep::Stay,
    }
}

fn handle_footer_key(state: &mut EditorState, doc: &EditorDoc, key: KeyEvent) -> EditorStep {
    match key.code {
        KeyCode::Enter => request_leave(state, doc, LeaveTarget::AskClaude),
        KeyCode::Up | KeyCode::Left => move_up_from_footer(state, doc),
        KeyCode::Esc => request_leave(state, doc, LeaveTarget::Close),
        _ => EditorStep::Stay,
    }
}

fn handle_shared_key(state: &mut EditorState, key: KeyEvent) -> Option<EditorStep> {
    match key.code {
        KeyCode::Tab => Some(switch_pane(state, true)),
        KeyCode::BackTab => Some(switch_pane(state, false)),
        KeyCode::Char('p') => {
            state.is_preview_open = !state.is_preview_open;
            Some(EditorStep::Redraw)
        }
        _ => None,
    }
}

pub fn handle_editor_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
) -> EditorStep {
    if state.leave_prompt.is_some() {
        return handle_leave_key(state, key);
    }
    let is_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if is_ctrl && key.code == KeyCode::Char('s') {
        return EditorStep::Save;
    }
    if is_ctrl && key.code == KeyCode::Char('c') {
        return request_leave(state, doc, LeaveTarget::Close);
    }
    if state.is_preview_only() {
        return handle_preview_only_key(state, doc, key);
    }
    handle_pane_key(state, doc, key, is_ctrl)
}

fn handle_preview_only_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
) -> EditorStep {
    if let Some(step) = handle_shared_key(state, key) {
        return step;
    }
    match key.code {
        KeyCode::Esc => handle_pane_key(state, doc, key, false),
        _ => EditorStep::Stay,
    }
}

fn handle_pane_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
    is_ctrl: bool,
) -> EditorStep {
    if state.import_path.is_some() {
        return handle_import_key(state, doc, key);
    }
    if state.input.is_some() {
        return handle_input_key(state, doc, key);
    }
    if state.new_layer_type.is_some() {
        return handle_layer_picker_key(state, doc, key);
    }
    if is_ctrl {
        return EditorStep::Stay;
    }
    if let Some(step) = handle_shared_key(state, key) {
        return step;
    }
    match state.pane {
        Pane::Sections => handle_sections_key(state, doc, key),
        Pane::Fields => handle_fields_key(state, doc, key),
        Pane::Footer => handle_footer_key(state, doc, key),
    }
}
