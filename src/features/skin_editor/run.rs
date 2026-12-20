use std::path::Path;
use std::time::Duration;

use super::doc::{EditorDoc, save_doc};
use super::keys::handle_editor_key;
use super::state::{EditorExit, EditorState, EditorStep};
use super::view::render_editor;
use crate::skin::Skin;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

fn save_and_report(
    state: &mut EditorState,
    doc: &mut EditorDoc,
    launcher_dir: &Path,
) -> Option<EditorExit> {
    match save_doc(doc, launcher_dir) {
        Ok(_) => Some(EditorExit::Saved(doc.name.clone())),
        Err(message) => {
            state.message = Some(message);
            None
        }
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
    let mut needs_draw = true;
    loop {
        if needs_draw {
            let (columns, rows) = session.size();
            let size = (columns as u16, rows as u16);
            let frame = render_editor(&state, &doc, size, &skin.colors, &painter);
            session.draw_rows(&frame, 0);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let step = match received {
            Input::Key(key) => handle_editor_key(&mut state, &mut doc, key),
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
