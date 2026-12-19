use std::io::ErrorKind;

use crossterm::event::{KeyCode, KeyEvent};

use super::complete::find_byte_at;
use super::{Action, Outcome, Picker, is_control_shortcut};
use crate::chats::Chat;
use crate::chats::rename::{clean_title, rename_chat};

pub(super) struct RenameState {
    pub chat_index: usize,
    pub text: String,
    pub cursor: usize,
}

fn describe_rename_failure(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "chat file is missing, not renamed".to_string(),
        _ => format!("could not rename: {error}"),
    }
}

impl Picker {
    pub fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    pub fn edited_text(&self) -> (&str, usize) {
        match &self.rename {
            Some(state) => (&state.text, state.cursor),
            None => (&self.query, self.cursor),
        }
    }

    pub(super) fn start_rename(&mut self, chats: &[Chat]) -> Action {
        if self.is_folder_view {
            return Action::None;
        }
        let Some(hit) = self.hits.get(self.selected) else {
            return Action::None;
        };
        let Some(chat) = chats.get(hit.index) else {
            return Action::None;
        };
        self.message = None;
        self.last_click = None;
        self.rename = Some(RenameState {
            chat_index: hit.index,
            text: chat.title.clone(),
            cursor: chat.title.chars().count(),
        });
        Action::Redraw
    }

    pub(super) fn handle_rename_key(&mut self, key: KeyEvent, chats: &[Chat]) -> Action {
        if is_control_shortcut(&key) {
            return self.handle_rename_shortcut(key.code);
        }
        match key.code {
            KeyCode::Enter => self.save_rename(chats),
            KeyCode::Esc => self.cancel_rename(),
            KeyCode::Char(letter) => self.edit_rename(|state| insert_at_cursor(state, letter)),
            KeyCode::Backspace => self.edit_rename(delete_before_cursor),
            KeyCode::Delete => self.edit_rename(delete_at_cursor),
            KeyCode::Left => {
                self.edit_rename(|state| state.cursor = state.cursor.saturating_sub(1))
            }
            KeyCode::Right => self.edit_rename(|state| state.cursor += 1),
            KeyCode::Home => self.edit_rename(|state| state.cursor = 0),
            KeyCode::End => self.edit_rename(|state| state.cursor = usize::MAX),
            _ => Action::None,
        }
    }

    fn handle_rename_shortcut(&mut self, code: KeyCode) -> Action {
        match code {
            KeyCode::Char('c' | 'C') => Action::Done(Outcome::Leave),
            _ => Action::None,
        }
    }

    pub(super) fn cancel_rename(&mut self) -> Action {
        self.rename = None;
        Action::Redraw
    }

    fn edit_rename(&mut self, edit: impl FnOnce(&mut RenameState)) -> Action {
        let Some(state) = &mut self.rename else {
            return Action::None;
        };
        edit(state);
        state.cursor = state.cursor.min(state.text.chars().count());
        Action::Redraw
    }

    fn save_rename(&mut self, chats: &[Chat]) -> Action {
        let Some(state) = self.rename.take() else {
            return Action::None;
        };
        let Some(chat) = chats.get(state.chat_index) else {
            return Action::Redraw;
        };
        let Some(title) = clean_title(&state.text).filter(|title| *title != chat.title) else {
            return Action::Redraw;
        };
        match rename_chat(&chat.transcript, &chat.id, &title) {
            Ok(()) => {
                self.saved_title = Some((state.chat_index, title));
                self.show_notice("renamed");
            }
            Err(error) => self.show_error(describe_rename_failure(&error)),
        }
        Action::Redraw
    }

    pub fn apply_saved_title(&mut self, chats: &mut [Chat]) {
        let Some((index, title)) = self.saved_title.take() else {
            return;
        };
        if let Some(chat) = chats.get_mut(index) {
            chat.title = title;
        }
    }

    pub(super) fn show_error(&mut self, text: String) {
        self.message = Some(text);
        self.is_notice = false;
    }

    fn show_notice(&mut self, text: &str) {
        self.message = Some(text.to_string());
        self.is_notice = true;
    }
}

fn insert_at_cursor(state: &mut RenameState, letter: char) {
    let at = find_byte_at(&state.text, state.cursor);
    state.text.insert(at, letter);
    state.cursor += 1;
}

fn delete_before_cursor(state: &mut RenameState) {
    if state.cursor == 0 {
        return;
    }
    state.cursor -= 1;
    delete_at_cursor(state);
}

fn delete_at_cursor(state: &mut RenameState) {
    let at = find_byte_at(&state.text, state.cursor);
    if at < state.text.len() {
        state.text.remove(at);
    }
}
