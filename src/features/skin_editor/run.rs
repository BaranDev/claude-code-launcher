use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::actions_list::list_editor_actions;
use super::doc::{EditorDoc, save_doc};
use super::keys::handle_editor_key;
use super::leave_prompt::LeaveTarget;
use super::state::{EditorExit, EditorState, EditorStep};
use super::view::{is_editor_too_small, render_editor};
use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{ActionsBox, ActionsStep};
use crate::skin::{Skin, find_size_warning};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

fn path_length(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

pub fn save_and_report(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    launcher_dir: &Path,
) -> Option<EditorExit> {
    let pending = state.pending_exit.take();
    match save_doc(doc, launcher_dir) {
        Ok(path) if find_size_warning(path_length(&path)).is_some() => {
            state.message = find_size_warning(path_length(&path)).map(str::to_string);
            None
        }
        Ok(_) if pending == Some(LeaveTarget::AskClaude) => {
            Some(EditorExit::SavedAskClaude(doc.name.clone()))
        }
        Ok(_) => Some(EditorExit::Saved(doc.name.clone())),
        Err(message) => {
            state.message = Some(message);
            None
        }
    }
}

fn is_leave_key(key: KeyEvent) -> bool {
    let is_ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
    is_ctrl_c || key.code == KeyCode::Esc
}

pub fn route_key(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    key: KeyEvent,
    is_too_small: bool,
) -> EditorStep {
    if !is_too_small {
        return handle_editor_key(state, doc, key);
    }
    match (is_leave_key(key), doc.is_dirty) {
        (true, false) => EditorStep::Close,
        _ => EditorStep::Stay,
    }
}

pub fn run_skin_editor(
    session: &mut Session,
    mut doc: EditorDoc,
    launcher_dir: &Path,
    skin: &Skin,
) -> EditorExit {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let mut state = EditorState::new(launcher_dir.join("cache"));
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    loop {
        if needs_draw {
            let (columns, rows) = session.size();
            let size = (columns as u16, rows as u16);
            let frame = render_editor(&state, &doc, size, &skin.colors, &painter);
            session.draw_rows(&frame, 0);
            let groups = list_editor_actions(&state);
            draw_actions_box(
                session,
                &actions,
                &groups,
                (columns, rows),
                &skin.colors,
                &painter,
            );
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_editor_actions(&state);
        if let Some(actions_step) = actions.take_input(&received, &groups, session.size().1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => {
                let (columns, rows) = session.size();
                state.columns = columns;
                let is_small = is_editor_too_small((columns, rows));
                route_key(&mut state, &mut doc, key, is_small)
            }
            Input::Resize(..) => {
                session.clear();
                EditorStep::Redraw
            }
            Input::Wheel(_) | Input::Click { .. } => EditorStep::Stay,
        };
        match step {
            EditorStep::Stay => {}
            EditorStep::Redraw => needs_draw = true,
            EditorStep::Close => return EditorExit::Closed,
            EditorStep::AskClaude => return EditorExit::AskClaude,
            EditorStep::Save => {
                if let Some(exit) = save_and_report(&mut state, &mut doc, launcher_dir) {
                    return exit;
                }
                needs_draw = true;
            }
        }
    }
}
