use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::log::log_event;
use crate::profiles::{find_shared_dir, list_launcher_dirs};
use crate::settings::save_toml;

const FILE_NAME: &str = "saved-tabs.toml";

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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSets {
    pub joined: Vec<PathBuf>,
    pub sets: Vec<TabSet>,
}

impl TabSet {
    fn replace_chat_ids(&mut self, old_ids: &[String], new_id: &str) {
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

impl TabSets {
    pub fn load(launcher_dir: &Path) -> TabSets {
        let shared = find_shared_dir(launcher_dir);
        let mut all = TabSets::read(&shared);
        for other in list_launcher_dirs(launcher_dir) {
            if other != shared && !all.joined.contains(&other) {
                all.add_missing(&TabSets::read(&other));
                all.joined.push(other);
            }
        }
        all
    }

    fn read(launcher_dir: &Path) -> TabSets {
        let path = launcher_dir.join(FILE_NAME);
        let Ok(bytes) = fs::read(&path) else {
            return TabSets::default();
        };
        let text = String::from_utf8_lossy(&bytes);
        toml::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(&path, launcher_dir.join(format!("{FILE_NAME}.bak")));
            log_event(launcher_dir, "error saved tabs file damaged");
            TabSets::default()
        })
    }

    pub fn save(&self, launcher_dir: &Path) -> io::Result<()> {
        save_toml(&find_shared_dir(launcher_dir), FILE_NAME, self)
    }

    pub fn find(&self, name: &str) -> Option<&TabSet> {
        self.sets.iter().find(|set| set.name == name)
    }

    pub fn put(&mut self, set: TabSet) {
        self.remove(&set.name);
        self.sets.push(set);
    }

    pub fn rename(&mut self, name: &str, new_name: &str) -> bool {
        if name != new_name && self.find(new_name).is_some() {
            return false;
        }
        if let Some(set) = self.sets.iter_mut().find(|set| set.name == name) {
            set.name = new_name.to_string();
        }
        true
    }

    pub fn remove(&mut self, name: &str) {
        self.sets.retain(|set| set.name != name);
    }

    pub fn replace_chat_ids(&mut self, old_ids: &[String], new_id: &str) {
        for set in &mut self.sets {
            set.replace_chat_ids(old_ids, new_id);
        }
    }

    pub fn add_missing(&mut self, incoming: &TabSets) {
        for set in &incoming.sets {
            if self.find(&set.name).is_none() {
                self.sets.push(set.clone());
            }
        }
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

    fn list_names(sets: &TabSets) -> Vec<&str> {
        sets.sets.iter().map(|set| set.name.as_str()).collect()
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
        let mut sets = TabSets::default();
        sets.put(morning.clone());
        sets.put(set("Shop", &["d"]));
        sets.save(launcher.path()).unwrap();
        let loaded = TabSets::load(launcher.path());
        assert_eq!(loaded, sets);
        assert_eq!(loaded.find("Morning"), Some(&morning));
    }

    #[test]
    fn a_damaged_file_is_kept_next_to_the_new_one() {
        let launcher = tempfile::tempdir().unwrap();
        let path = launcher.path().join(FILE_NAME);
        fs::write(&path, "[[sets]]\nname = = 1").unwrap();
        let mut sets = TabSets::load(launcher.path());
        assert_eq!(sets, TabSets::default());
        sets.put(set("Morning", &["a"]));
        sets.save(launcher.path()).unwrap();
        assert_eq!(TabSets::load(launcher.path()), sets);
        let backup = launcher.path().join("saved-tabs.toml.bak");
        assert_eq!(fs::read_to_string(backup).unwrap(), "[[sets]]\nname = = 1");
    }

    #[test]
    fn saving_under_the_same_name_replaces_only_that_set() {
        let mut sets = TabSets::default();
        sets.put(set("Morning", &["a", "b"]));
        sets.put(set("Shop", &["c"]));
        sets.put(set("Morning", &["d"]));
        assert_eq!(list_names(&sets), ["Shop", "Morning"]);
        assert_eq!(sets.find("Morning"), Some(&set("Morning", &["d"])));
    }

    #[test]
    fn a_rename_never_swallows_another_set() {
        let mut sets = TabSets::default();
        sets.put(set("Morning", &["a"]));
        sets.put(set("Shop", &["b"]));
        assert!(!sets.rename("Morning", "Shop"));
        assert!(sets.rename("Morning", "Morning"));
        assert!(sets.rename("Morning", "Evening"));
        assert_eq!(sets.find("Evening").unwrap().chats, [saved("a")]);
        sets.remove("Shop");
        assert_eq!(list_names(&sets), ["Evening"]);
    }

    #[test]
    fn a_set_follows_a_chat_that_got_a_new_id() {
        let mut sets = TabSets::default();
        sets.put(set("Morning", &["old", "b", "new"]));
        sets.replace_chat_ids(&["old".to_string()], "new");
        assert_eq!(sets.sets[0].chats, [saved("new"), saved("b")]);
    }

    #[test]
    fn sets_from_another_computer_never_replace_your_own() {
        let mut sets = TabSets::default();
        sets.put(set("Morning", &["mine"]));
        let mut incoming = TabSets::default();
        incoming.put(set("Morning", &["theirs"]));
        incoming.put(set("Shop", &["b"]));
        sets.add_missing(&incoming);
        assert_eq!(list_names(&sets), ["Morning", "Shop"]);
        assert_eq!(sets.find("Morning"), Some(&set("Morning", &["mine"])));
    }
}
