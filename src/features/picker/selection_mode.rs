use super::rename::RenameTarget;
use super::rows::RowKey;
use super::{Action, Picker};
use crate::chats::Chat;

impl Picker {
    pub(super) fn is_selecting(&self) -> bool {
        self.selecting
    }

    pub(super) fn press_group_key(&mut self, chats: &[Chat]) -> Action {
        match (self.is_selecting(), self.marked.is_empty()) {
            (false, _) => self.start_selecting(chats),
            (true, true) => self.stop_selecting(),
            (true, false) => self.begin_rename(RenameTarget::NewGroup, String::new()),
        }
    }

    fn start_selecting(&mut self, chats: &[Chat]) -> Action {
        if chats.is_empty() {
            return Action::None;
        }
        self.selecting = true;
        Action::Redraw
    }

    pub(super) fn stop_selecting(&mut self) -> Action {
        self.clear_selection();
        Action::Redraw
    }

    pub(super) fn clear_selection(&mut self) {
        self.selecting = false;
        self.marked.clear();
    }

    pub(super) fn toggle_chat_selection(&mut self, chats: &[Chat]) -> Action {
        let Some(RowKey::Chat(id)) = self.selected_key(chats) else {
            return Action::None;
        };
        if !self.marked.remove(&id) {
            self.marked.insert(id);
        }
        Action::Redraw
    }
}
