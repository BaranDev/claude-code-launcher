use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::Organization;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedChat {
    pub folder: String,
    pub chat_id: Option<String>,
    pub background_id: Option<String>,
    pub is_side_by_side: bool,
    pub side_place: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSet {
    pub name: String,
    pub saved_ms: i64,
    pub chats: Vec<SavedChat>,
}

impl TabSet {
    pub(super) fn replace_chat_ids(&mut self, old_ids: &[String], new_id: &str) {
        for chat in &mut self.chats {
            let is_old = chat.chat_id.as_ref().is_some_and(|id| old_ids.contains(id));
            if is_old {
                chat.chat_id = Some(new_id.to_string());
            }
        }
        let mut seen = HashSet::new();
        self.chats
            .retain(|chat| chat.chat_id.is_none() || seen.insert(chat.chat_id.clone()));
    }
}

impl Organization {
    pub fn find_tab_set(&self, name: &str) -> Option<&TabSet> {
        self.tab_sets.iter().find(|set| set.name == name)
    }

    pub fn save_tab_set(&mut self, set: TabSet) {
        self.remove_tab_set(&set.name);
        self.tab_sets.push(set);
    }

    pub fn rename_tab_set(&mut self, name: &str, new_name: &str) -> bool {
        if name != new_name && self.find_tab_set(new_name).is_some() {
            return false;
        }
        if let Some(set) = self.tab_sets.iter_mut().find(|set| set.name == name) {
            set.name = new_name.to_string();
        }
        true
    }

    pub fn remove_tab_set(&mut self, name: &str) {
        self.tab_sets.retain(|set| set.name != name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(chat_id: &str) -> SavedChat {
        SavedChat {
            folder: "/work".to_string(),
            chat_id: Some(chat_id.to_string()),
            ..SavedChat::default()
        }
    }

    fn set(name: &str, chat_ids: &[&str]) -> TabSet {
        TabSet {
            name: name.to_string(),
            saved_ms: 5,
            chats: chat_ids.iter().map(|id| saved(id)).collect(),
        }
    }

    #[test]
    fn a_set_keeps_its_order_and_sides_through_a_save_and_load() {
        let launcher = tempfile::tempdir().unwrap();
        let mut morning = set("Morning", &["c", "a", "b"]);
        morning.chats[0].is_side_by_side = true;
        morning.chats[2].is_side_by_side = true;
        morning.chats[0].side_place = 1;
        morning.chats.push(SavedChat {
            folder: "/new".to_string(),
            ..SavedChat::default()
        });
        let mut organization = Organization::default();
        organization.toggle_favorite_chat("a");
        organization.move_to_group(&["b".to_string()], "group");
        organization.save_tab_set(morning.clone());
        organization.save(launcher.path()).unwrap();
        let loaded = Organization::load(launcher.path());
        assert_eq!(loaded, organization);
        assert_eq!(loaded.tab_sets, [morning]);
    }

    #[test]
    fn saving_under_the_same_name_replaces_only_that_set() {
        let mut organization = Organization::default();
        organization.save_tab_set(set("Morning", &["a", "b"]));
        organization.save_tab_set(set("Shop", &["c"]));
        organization.save_tab_set(set("Morning", &["d"]));
        let names: Vec<&str> = organization
            .tab_sets
            .iter()
            .map(|set| set.name.as_str())
            .collect();
        assert_eq!(names, ["Shop", "Morning"]);
        assert_eq!(
            organization.find_tab_set("Morning"),
            Some(&set("Morning", &["d"]))
        );
    }

    #[test]
    fn a_rename_never_swallows_another_set() {
        let mut organization = Organization::default();
        organization.save_tab_set(set("Morning", &["a"]));
        organization.save_tab_set(set("Shop", &["b"]));
        assert!(!organization.rename_tab_set("Morning", "Shop"));
        assert!(organization.rename_tab_set("Morning", "Morning"));
        assert!(organization.rename_tab_set("Morning", "Evening"));
        assert_eq!(
            organization.find_tab_set("Evening").unwrap().chats,
            [saved("a")]
        );
        organization.remove_tab_set("Shop");
        assert_eq!(organization.tab_sets.len(), 1);
    }

    #[test]
    fn a_set_follows_a_chat_that_got_a_new_id() {
        let mut organization = Organization::default();
        organization.save_tab_set(set("Morning", &["old", "b", "new"]));
        organization.replace_chat_ids(&["old".to_string()], "new");
        assert_eq!(organization.tab_sets[0].chats, [saved("new"), saved("b")]);
    }

    #[test]
    fn a_missing_chat_stays_in_its_set() {
        let mut organization = Organization::default();
        organization.save_tab_set(set("Morning", &["gone"]));
        organization.forget_missing(&HashSet::new());
        assert_eq!(organization.tab_sets.len(), 1);
    }
}
