use crossterm::event::KeyCode;

use super::complete::{accept_suggestion, find_popup_area, find_suggestions};
use super::{Action, Layout, Picker, Rect};
use crate::chats::Chat;

impl Picker {
    pub(super) fn refresh_suggestions(&mut self) {
        let found = find_suggestions(&self.query, self.cursor);
        let span = found.as_ref().map(|found| (found.start, found.end));
        if span == self.dismissed {
            self.suggestions = None;
            return;
        }
        self.dismissed = None;
        self.suggestions = found;
    }

    pub(super) fn is_popup_visible(&self, layout: &Layout) -> bool {
        let Some(suggestions) = &self.suggestions else {
            return false;
        };
        find_popup_area(suggestions, self.find_text_before(suggestions), layout).is_some()
    }

    pub(super) fn handle_popup_key(&mut self, code: KeyCode, chats: &[Chat]) -> Option<Action> {
        match code {
            KeyCode::Up => Some(self.move_suggestion(-1)),
            KeyCode::Down => Some(self.move_suggestion(1)),
            KeyCode::Tab | KeyCode::Enter => Some(self.apply_suggestion(chats)),
            KeyCode::Esc => Some(self.dismiss_suggestions()),
            _ => None,
        }
    }

    fn move_suggestion(&mut self, step: isize) -> Action {
        let Some(suggestions) = &mut self.suggestions else {
            return Action::None;
        };
        let count = suggestions.items.len() as isize;
        suggestions.selected = (suggestions.selected as isize + step).rem_euclid(count) as usize;
        Action::Redraw
    }

    fn apply_suggestion(&mut self, chats: &[Chat]) -> Action {
        let Some(suggestions) = self.suggestions.take() else {
            return Action::None;
        };
        let (query, cursor) = accept_suggestion(&self.query, &suggestions);
        self.query = query;
        self.cursor = cursor;
        self.change_query(chats)
    }

    fn dismiss_suggestions(&mut self) -> Action {
        self.dismissed = self
            .suggestions
            .take()
            .map(|suggestions| (suggestions.start, suggestions.end));
        Action::Redraw
    }

    pub(super) fn find_popup_rect(&self, layout: &Layout) -> Option<Rect> {
        let suggestions = self.suggestions.as_ref()?;
        find_popup_area(suggestions, self.find_text_before(suggestions), layout)
    }

    pub(super) fn click_suggestion(&mut self, popup_row: usize, chats: &[Chat]) -> Action {
        let Some(suggestions) = &mut self.suggestions else {
            return Action::None;
        };
        let Some(index) = popup_row.checked_sub(1) else {
            return Action::None;
        };
        if index >= suggestions.items.len() {
            return Action::None;
        }
        suggestions.selected = index;
        self.apply_suggestion(chats)
    }
}
