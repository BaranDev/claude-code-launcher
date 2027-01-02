use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent};
use toml::Value;

use super::doc::{EditorDoc, read_value};
use super::import::import_picture;
use super::rows::{Row, find_selected_row};
use super::state::{EditorState, EditorStep};
use crate::features::picker::folders::{locate_typed, normalize_typed, trim_typed};
use crate::features::picker::is_control_shortcut;

fn is_png_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".png")
}

fn list_matching_names(parent: &Path, prefix: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let wanted = prefix.to_lowercase();
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_match = name.to_lowercase().starts_with(&wanted);
            let is_folder = entry.path().is_dir();
            match (is_match, is_folder, is_png_name(&name)) {
                (true, true, _) => Some(format!("{name}{MAIN_SEPARATOR}")),
                (true, false, true) => Some(name),
                _ => None,
            }
        })
        .collect();
    names.sort();
    names
}

fn find_common_prefix(names: &[String]) -> Option<String> {
    let first = names.first()?;
    let length = names
        .iter()
        .skip(1)
        .fold(first.chars().count(), |length, name| {
            first
                .chars()
                .zip(name.chars())
                .take(length)
                .take_while(|(left, right)| left.eq_ignore_ascii_case(right))
                .count()
        });
    Some(first.chars().take(length).collect())
}

pub fn complete_path(typed: &str, home: &Path) -> Option<String> {
    let normalized = normalize_typed(trim_typed(typed));
    let target = locate_typed(typed, home)?;
    let head = normalized.strip_suffix(target.prefix.as_str())?;
    let names = list_matching_names(&target.parent, &target.prefix);
    let common = find_common_prefix(&names)?;
    Some(format!("{head}{common}"))
}

pub fn resolve_typed_file(typed: &str, home: &Path) -> Option<PathBuf> {
    let target = locate_typed(typed, home)?;
    Some(target.parent.join(target.prefix))
}

fn find_home() -> PathBuf {
    crate::app::find_home_dir().unwrap_or_default()
}

fn read_frame_count(doc: &EditorDoc, row: &Row) -> u32 {
    let Row::LayerField(at, _) = row else {
        return 1;
    };
    match read_value(doc, &format!("layers.{at}.frames")) {
        Some(Value::Integer(count)) => count.clamp(1, i64::from(u32::MAX)) as u32,
        _ => 1,
    }
}

pub fn open_import_input(state: &mut EditorState) {
    state.import_path = Some(String::new());
    state.message = None;
}

fn complete_import_input(state: &mut EditorState) {
    let Some(typed) = state.import_path.as_mut() else {
        return;
    };
    if let Some(completed) = complete_path(typed, &find_home()) {
        *typed = completed;
    }
}

fn submit_import(state: &mut EditorState, doc: &mut EditorDoc) -> EditorStep {
    let (Some(typed), Some(row)) = (state.import_path.clone(), find_selected_row(state, doc))
    else {
        state.import_path = None;
        return EditorStep::Redraw;
    };
    let Some(file) = resolve_typed_file(&typed, &find_home()) else {
        state.message = Some("Type the path of a PNG file".to_string());
        return EditorStep::Redraw;
    };
    let outcome = import_picture(doc, &row.read_path(), &file, read_frame_count(doc, &row));
    if outcome.is_ok() {
        state.import_path = None;
    }
    state.message = Some(outcome.unwrap_or_else(|message| message));
    EditorStep::Redraw
}

fn edit_import_input(state: &mut EditorState, change: impl FnOnce(&mut String)) {
    if let Some(typed) = state.import_path.as_mut() {
        change(typed);
    }
}

pub fn handle_import_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
) -> EditorStep {
    match key.code {
        KeyCode::Esc => state.import_path = None,
        KeyCode::Enter => return submit_import(state, doc),
        KeyCode::Tab => complete_import_input(state),
        KeyCode::Backspace => edit_import_input(state, |typed| {
            typed.pop();
        }),
        KeyCode::Char(glyph) if !is_control_shortcut(&key) => {
            edit_import_input(state, |typed| typed.push(glyph))
        }
        _ => return EditorStep::Stay,
    }
    EditorStep::Redraw
}
