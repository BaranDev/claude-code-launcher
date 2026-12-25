use super::Picker;
use super::directory::PickerView;
use super::rows::{ListRow, RowKey, build_chat_rows, flat_chat_rows};
use crate::chats::Chat;
use crate::search::{Hit, parse_query};

impl Picker {
    pub(super) fn is_searching(&self) -> bool {
        !parse_query(&self.query).words.is_empty()
    }

    pub(super) fn rebuild_rows(&mut self, chats: &[Chat]) {
        self.rows = match (self.is_folder_view, self.current_view()) {
            (true, _) => flat_chat_rows(self.hits.len()),
            (false, PickerView::Directory) => self.directory_rows(chats),
            (false, PickerView::SavedTabs) => self.list_tab_set_rows(chats),
            (false, PickerView::Chats) => build_chat_rows(
                &self.hits,
                chats,
                &self.organization,
                &self.open_groups,
                self.is_searching(),
            ),
        };
    }

    pub(super) fn refresh_rows(&mut self, chats: &[Chat], anchor: Option<RowKey>) {
        self.rebuild_rows(chats);
        let found = anchor.and_then(|key| self.find_row_of(&key, chats));
        self.selected =
            found.unwrap_or_else(|| self.selected.min(self.rows.len().saturating_sub(1)));
        self.reveal_pages();
    }

    pub(super) fn refresh_after_visit(&mut self, chats: &[Chat], opened: Option<RowKey>) {
        if chats.is_empty() {
            self.open_folder_view(chats);
            return;
        }
        self.refresh_hits(chats);
        self.refresh_rows(chats, opened);
    }

    pub(super) fn show_every_chat(&mut self, chats: &[Chat], opened: Option<&str>) {
        self.reset_query(chats);
        self.selected = opened
            .and_then(|id| self.find_row_with(id, chats))
            .unwrap_or(0);
        self.reveal_pages();
    }

    fn find_row_with(&self, chat_id: &str, chats: &[Chat]) -> Option<usize> {
        let find_group_row = || {
            let group = self.organization.group_of(chat_id)?;
            self.find_row_of(&RowKey::Group(group.id.clone()), chats)
        };
        self.find_row_of(&RowKey::Chat(chat_id.to_string()), chats)
            .or_else(find_group_row)
    }

    fn find_row_of(&self, key: &RowKey, chats: &[Chat]) -> Option<usize> {
        (0..self.rows.len()).find(|&index| self.find_row_key_at(index, chats).as_ref() == Some(key))
    }

    pub(super) fn find_row_key_at(&self, index: usize, chats: &[Chat]) -> Option<RowKey> {
        match self.rows.get(index)? {
            ListRow::Chat { hit, .. } => {
                let found = self.hits.get(*hit)?;
                chats
                    .get(found.index)
                    .map(|chat| RowKey::Chat(chat.id.clone()))
            }
            ListRow::Group { group_id, .. } => Some(RowKey::Group(group_id.clone())),
            ListRow::Branch { key, .. } => Some(RowKey::Branch(key.clone())),
            ListRow::TabSet { name } => Some(RowKey::TabSet(name.clone())),
        }
    }

    pub(super) fn selected_key(&self, chats: &[Chat]) -> Option<RowKey> {
        self.find_row_key_at(self.selected, chats)
    }

    pub(super) fn find_selected_hit(&self) -> Option<Hit> {
        match self.rows.get(self.selected)? {
            ListRow::Chat { hit, .. } => self.hits.get(*hit).copied(),
            _ => None,
        }
    }

    pub(super) fn find_selected_chat(&self) -> Option<usize> {
        self.find_selected_hit().map(|hit| hit.index)
    }

    pub(super) fn shown_count(&self) -> usize {
        match self.is_folder_view {
            true => self.rows.len(),
            false => self.shown_rows.min(self.rows.len()),
        }
    }

    pub(super) fn reveal_pages(&mut self) {
        while self.selected + 1 >= self.shown_rows && self.shown_rows < self.rows.len() {
            self.shown_rows += self.page_size;
        }
    }
}
