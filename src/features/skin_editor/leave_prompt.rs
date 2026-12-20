use crossterm::event::{KeyCode, KeyEvent};

use super::doc::EditorDoc;
use super::state::{EditorState, EditorStep};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveTarget {
    Close,
    AskClaude,
}

fn build_leave_step(target: LeaveTarget) -> EditorStep {
    match target {
        LeaveTarget::Close => EditorStep::Close,
        LeaveTarget::AskClaude => EditorStep::AskClaude,
    }
}

pub fn request_leave(state: &mut EditorState, doc: &EditorDoc, target: LeaveTarget) -> EditorStep {
    if !doc.is_dirty {
        return build_leave_step(target);
    }
    state.leave_prompt = Some(target);
    state.message = None;
    EditorStep::Redraw
}

pub fn describe_leave_prompt(doc: &EditorDoc) -> String {
    format!(
        "Save changes to {}? s save, d discard, esc keep editing",
        doc.name
    )
}

pub fn handle_leave_key(state: &mut EditorState, key: KeyEvent) -> EditorStep {
    let Some(target) = state.leave_prompt else {
        return EditorStep::Stay;
    };
    match key.code {
        KeyCode::Char('s') | KeyCode::Enter => {
            state.leave_prompt = None;
            state.pending_exit = Some(target);
            EditorStep::Save
        }
        KeyCode::Char('d') => {
            state.leave_prompt = None;
            build_leave_step(target)
        }
        KeyCode::Esc => {
            state.leave_prompt = None;
            EditorStep::Redraw
        }
        _ => EditorStep::Stay,
    }
}
