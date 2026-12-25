use std::path::Path;

use super::directory::PickerView;
use super::rename::RenameTarget;
use super::rows::RowKey;
use super::{Action, Picker};
use crate::chats::Chat;
use crate::chats::trash::list_trashed_chats;
use crate::log::{log_event, shorten_id};
use crate::organize::Organization;

pub(super) fn load_organization(launcher_dir: &Path, chats: &[Chat]) -> Organization {
    let stored = Organization::load(launcher_dir);
    let mut organization = stored.clone();
    for chat in chats {
        organization.replace_chat_ids(&chat.previous_ids, &chat.id);
    }
    if organization != stored {
        let _ = organization.save(launcher_dir);
    }
    let trashed = list_trashed_chats(launcher_dir);
    let trashed_ids = trashed
        .iter()
        .flat_map(|chat| [&chat.id].into_iter().chain(&chat.previous_ids));
    let known_ids = chats
        .iter()
        .map(|chat| &chat.id)
        .chain(trashed_ids)
        .map(String::as_str)
        .collect();
    organization.forget_missing(&known_ids);
    organization
}

impl Picker {
    pub(super) fn handle_organize_shortcut(
        &mut self,
        letter: char,
        chats: &[Chat],
    ) -> Option<Action> {
        if self.is_folder_view {
            return None;
        }
        if letter == 'd' {
            return Some(self.show_next_view(chats));
        }
        if self.view == PickerView::SavedTabs && letter == 'x' {
            return Some(self.press_delete_key(chats));
        }
        if self.view != PickerView::Chats {
            return None;
        }
        match letter {
            'f' => Some(self.toggle_favorite_selected(chats)),
            'g' => Some(self.press_group_key(chats)),
            'x' => Some(self.press_delete_key(chats)),
            _ => None,
        }
    }

    fn toggle_favorite_selected(&mut self, chats: &[Chat]) -> Action {
        let Some(key) = self.selected_key(chats) else {
            return Action::None;
        };
        match &key {
            RowKey::Chat(id) => {
                self.organization.toggle_favorite_chat(id);
                log_event(
                    &self.launcher_dir,
                    &format!("favorite id={}", shorten_id(id)),
                );
            }
            RowKey::Group(id) => {
                self.organization.toggle_favorite_group(id);
                log_event(&self.launcher_dir, "favorite group");
            }
            RowKey::Branch(_) | RowKey::TabSet(_) => return Action::None,
        }
        self.save_organization();
        self.refresh_rows(chats, Some(key));
        Action::Redraw
    }

    pub(super) fn save_new_group(&mut self, typed: &str, chats: &[Chat]) -> Action {
        let name = typed.trim();
        let ids: Vec<String> = self.marked.iter().cloned().collect();
        if name.is_empty() || ids.is_empty() {
            return Action::Redraw;
        }
        let group_id = self.organization.move_to_group(&ids, name);
        log_event(
            &self.launcher_dir,
            &format!("group_move count={}", ids.len()),
        );
        self.clear_selection();
        self.save_organization();
        self.refresh_rows(chats, Some(RowKey::Group(group_id)));
        Action::Redraw
    }

    pub(super) fn start_group_rename(&mut self, group_id: &str) -> Action {
        let Some(group) = self
            .organization
            .groups
            .iter()
            .find(|group| group.id == group_id)
        else {
            return Action::None;
        };
        let name = group.name.clone();
        self.begin_rename(RenameTarget::Group(group_id.to_string()), name)
    }

    pub(super) fn save_group_name(
        &mut self,
        group_id: &str,
        typed: &str,
        chats: &[Chat],
    ) -> Action {
        let name = typed.trim();
        if name.is_empty() {
            return Action::Redraw;
        }
        self.organization.rename_group(group_id, name);
        log_event(&self.launcher_dir, "group_rename");
        self.save_organization();
        self.refresh_rows(chats, Some(RowKey::Group(group_id.to_string())));
        Action::Redraw
    }

    pub(super) fn remove_group(&mut self, group_id: &str, chats: &[Chat]) -> Action {
        self.organization.remove_group(group_id);
        log_event(&self.launcher_dir, "group_remove");
        self.open_groups.remove(group_id);
        self.save_organization();
        self.refresh_rows(chats, None);
        Action::Redraw
    }

    pub(super) fn toggle_open_group(&mut self, group_id: &str, chats: &[Chat]) -> Action {
        if !self.open_groups.remove(group_id) {
            self.open_groups.insert(group_id.to_string());
        }
        self.refresh_rows(chats, Some(RowKey::Group(group_id.to_string())));
        Action::Redraw
    }

    pub(super) fn save_organization(&mut self) {
        if self.launcher_dir.as_os_str().is_empty() {
            return;
        }
        self.organization.tab_sets = Organization::load(&self.launcher_dir).tab_sets;
        let _ = self.organization.save(&self.launcher_dir);
    }
}
