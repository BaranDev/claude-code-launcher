use std::cmp::Reverse;

use super::directory::PickerView;
use super::folder_rows::format_chat_count;
use super::rename::RenameTarget;
use super::rows::{ListRow, RowKey};
use super::{Action, Picker};
use crate::chats::Chat;
use crate::features::chat_tabs::saved_tabs::find_saved_chat;
use crate::log::log_event;
use crate::organize::{Organization, TabSet};
use crate::search::parse_query;
use crate::text::fold_case;

pub(super) enum RemoveTarget {
    Chat(usize),
    TabSet(String),
}

fn is_match(set: &TabSet, chats: &[Chat], words: &[String]) -> bool {
    let titles = set.chats.iter().filter_map(|saved| {
        let chat = find_saved_chat(chats, saved)?;
        Some(chat.title.as_str())
    });
    let names: Vec<&str> = titles.chain([set.name.as_str()]).collect();
    let names = fold_case(&names.join(" "));
    words.iter().all(|word| names.contains(word))
}

impl Picker {
    pub(super) fn is_saved_view(&self) -> bool {
        self.view == PickerView::SavedTabs && !self.is_folder_view
    }

    pub(super) fn follow_tabs(&mut self, has_tabs: bool, chats: &[Chat]) {
        self.has_saved_tabs = has_tabs && self.is_manager;
        if self.view == PickerView::SavedTabs && !self.has_saved_tabs {
            self.switch_view(PickerView::Chats, chats);
        }
    }

    pub(super) fn list_tab_set_rows(&self, chats: &[Chat]) -> Vec<ListRow> {
        let words = parse_query(&self.query).words;
        let sets = self.organization.tab_sets.iter();
        let mut sets: Vec<&TabSet> = sets.filter(|set| is_match(set, chats, &words)).collect();
        sets.sort_by_key(|set| Reverse(set.saved_ms));
        sets.into_iter()
            .map(|set| ListRow::TabSet {
                name: set.name.clone(),
            })
            .collect()
    }

    pub(super) fn find_selected_set(&self) -> Option<&TabSet> {
        match self.rows.get(self.selected)? {
            ListRow::TabSet { name } => self.organization.find_tab_set(name),
            _ => None,
        }
    }

    pub(super) fn start_set_rename(&mut self, name: String) -> Action {
        self.begin_rename(RenameTarget::TabSet(name.clone()), name)
    }

    fn change_tab_sets(&mut self, change: impl FnOnce(&mut Organization)) {
        let mut stored = Organization::load(&self.launcher_dir);
        change(&mut stored);
        if let Err(error) = stored.save(&self.launcher_dir) {
            self.show_error(format!("could not save that, {error}"));
            return;
        }
        self.organization.tab_sets = stored.tab_sets;
    }

    pub(super) fn save_set_name(&mut self, name: &str, typed: &str, chats: &[Chat]) -> Action {
        let new_name = typed.trim();
        if new_name.is_empty() {
            return Action::Redraw;
        }
        let mut is_free = true;
        self.change_tab_sets(|stored| is_free = stored.rename_tab_set(name, new_name));
        if !is_free {
            self.show_error(format!("{new_name} exists already, pick another name"));
            return Action::Redraw;
        }
        log_event(&self.launcher_dir, "tab_set_rename");
        self.refresh_rows(chats, Some(RowKey::TabSet(new_name.to_string())));
        Action::Redraw
    }

    pub(super) fn ask_to_remove_set(&mut self, name: String) -> Action {
        self.last_click = None;
        self.show_error(format!(
            "Remove {name}? Enter removes it, Esc keeps it. Its chats stay."
        ));
        self.delete_target = Some(RemoveTarget::TabSet(name));
        Action::Redraw
    }

    pub(super) fn remove_set(&mut self, name: &str, chats: &[Chat]) -> Action {
        self.change_tab_sets(|stored| stored.remove_tab_set(name));
        log_event(&self.launcher_dir, "tab_set_remove");
        self.refresh_rows(chats, None);
        Action::Redraw
    }
}

pub(super) fn describe_set_size(set: &TabSet) -> String {
    format_chat_count(set.chats.len())
}

#[cfg(test)]
#[path = "saved_tabs_tests.rs"]
mod tests;
