use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};

use super::rows::RowKey;
use super::saved_tabs::RemoveTarget;
use super::{Action, Outcome, Picker, is_control_shortcut};
use crate::chats::Chat;
use crate::chats::accounts::trash_everywhere;
use crate::chats::running::is_chat_open;
use crate::log::{log_event, shorten_id};

impl Picker {
    pub(super) fn is_confirming_delete(&self) -> bool {
        self.delete_target.is_some()
    }

    pub(super) fn press_delete_key(&mut self, chats: &[Chat]) -> Action {
        if self.is_selecting() {
            return Action::None;
        }
        match self.selected_key(chats) {
            Some(RowKey::Group(group_id)) => self.remove_group(&group_id, chats),
            Some(RowKey::Chat(_)) => self.ask_to_delete(),
            Some(RowKey::TabSet(name)) => self.ask_to_remove_set(name),
            _ => Action::None,
        }
    }

    fn ask_to_delete(&mut self) -> Action {
        self.last_click = None;
        self.show_error(
            "Delete this chat? Enter deletes it, Esc keeps it. You can restore it for 30 days."
                .to_string(),
        );
        self.delete_target = self.find_selected_chat().map(RemoveTarget::Chat);
        Action::Redraw
    }

    pub(super) fn handle_delete_key(&mut self, key: KeyEvent, chats: &[Chat]) -> Action {
        let target = self.delete_target.take();
        self.message = None;
        if is_control_shortcut(&key) && key.code == KeyCode::Char('c') {
            return Action::Done(Outcome::Leave);
        }
        match (key.code, target) {
            (KeyCode::Enter, Some(RemoveTarget::Chat(index))) => {
                self.delete_unless_open(index, chats, is_chat_open)
            }
            (KeyCode::Enter, Some(RemoveTarget::TabSet(name))) => self.remove_set(&name, chats),
            _ => Action::Redraw,
        }
    }

    pub(super) fn delete_unless_open(
        &mut self,
        index: usize,
        chats: &[Chat],
        is_open: fn(&Chat, &Path, i64) -> bool,
    ) -> Action {
        let Some(chat) = chats.get(index) else {
            return Action::Redraw;
        };
        let now_ms = jiff::Timestamp::now().as_millisecond();
        if is_open(chat, &self.launcher_dir, now_ms) {
            self.show_error("this chat is open, close it first".to_string());
            return Action::Redraw;
        }
        match trash_everywhere(&self.launcher_dir, chat, now_ms) {
            Ok(()) => {
                log_event(
                    &self.launcher_dir,
                    &format!("chat_delete id={}", shorten_id(&chat.id)),
                );
                self.removed_chat = Some(index);
                self.show_notice("Deleted. Ctrl+T shows deleted chats.");
            }
            Err(error) => self.show_error(format!("could not delete the chat, {error}")),
        }
        Action::Redraw
    }

    pub(super) fn apply_removed_chat(&mut self, chats: &mut Vec<Chat>) -> bool {
        let Some(index) = self
            .removed_chat
            .take()
            .filter(|index| *index < chats.len())
        else {
            return false;
        };
        chats.remove(index);
        self.refresh_hits(chats);
        true
    }

    pub(super) fn refresh_hits(&mut self, chats: &[Chat]) {
        let (selected, scroll) = (self.selected, self.scroll);
        self.update_hits(chats);
        self.scroll = scroll;
        self.selected = selected.min(self.rows.len().saturating_sub(1));
        self.reveal_pages();
    }
}
