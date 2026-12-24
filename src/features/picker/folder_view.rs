use std::path::{MAIN_SEPARATOR_STR, Path};

use super::folders::{FolderRow, find_dir_key};
use super::{Action, FOLDER_TOKEN, Outcome, Picker, strip_scope_tokens};
use crate::chats::Chat;
use crate::search::{Hit, Via};

fn find_start_folder() -> Option<FolderRow> {
    let dir = std::env::current_dir().ok()?;
    Some(FolderRow {
        dir: dir.to_string_lossy().into_owned(),
        chats: 0,
        last_ms: None,
    })
}

impl Picker {
    pub(super) fn search_folders(&mut self, chats: &[Chat]) -> Vec<Hit> {
        let typed = strip_scope_tokens(&self.query);
        self.folders.refresh(chats, &typed, &self.home);
        if self.folders.rows.is_empty() && typed.is_empty() {
            self.folders.rows.extend(find_start_folder());
        }
        (0..self.folders.rows.len())
            .map(|index| Hit {
                index,
                via: Via::Name,
            })
            .collect()
    }

    pub fn open(&mut self, chats: &[Chat]) {
        match chats.is_empty() {
            true => self.open_folder_view(chats),
            false => self.update_hits(chats),
        }
    }

    pub fn open_folder_view(&mut self, chats: &[Chat]) {
        self.query = FOLDER_TOKEN.to_string();
        self.cursor = FOLDER_TOKEN.chars().count();
        self.update_hits(chats);
    }

    pub(super) fn toggle_folder_view(&mut self, chats: &[Chat]) -> Action {
        self.clear_selection();
        self.message = None;
        if self.is_folder_view {
            self.reset_query(chats);
            return Action::Redraw;
        }
        let highlighted = self
            .find_selected_hit()
            .and_then(|hit| chats.get(hit.index))
            .map(|chat| find_dir_key(&chat.dir));
        self.open_folder_view(chats);
        self.selected = highlighted
            .and_then(|key| {
                self.folders
                    .rows
                    .iter()
                    .position(|row| find_dir_key(&row.dir) == key)
            })
            .unwrap_or(0);
        Action::Redraw
    }

    pub(super) fn open_selected_folder(&mut self, chats: &[Chat]) -> Action {
        let Some(row) = self
            .folders
            .rows
            .get(self.selected)
            .filter(|_| self.is_folder_view)
        else {
            return Action::None;
        };
        let separator = match row.dir.ends_with(['/', '\\']) {
            true => "",
            false => MAIN_SEPARATOR_STR,
        };
        self.query = format!("{FOLDER_TOKEN}{}{separator}", row.dir);
        self.cursor = self.query.chars().count();
        self.change_query(chats)
    }

    pub(super) fn has_typed_words(&self) -> bool {
        self.query.chars().count() > self.count_hidden_letters()
    }

    pub(super) fn go_back(&mut self, chats: &[Chat]) -> Action {
        if self.is_manager && !self.is_folder_view && self.has_typed_words() {
            let hidden = self.count_hidden_letters();
            self.query.truncate(hidden);
            self.cursor = hidden;
            self.update_hits(chats);
            return Action::Redraw;
        }
        if !self.is_folder_view || chats.is_empty() {
            return Action::Done(Outcome::Leave);
        }
        self.message = None;
        self.reset_query(chats);
        Action::Redraw
    }

    pub(super) fn choose_folder(&mut self, home: &Path) -> Action {
        match self.folders.rows.get(self.selected) {
            Some(row) => {
                let dir = row.dir.clone();
                self.start_chat_in(dir)
            }
            None => self.start_new_chat(home),
        }
    }
}
