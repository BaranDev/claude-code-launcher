use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::profiles::{find_shared_dir, list_launcher_dirs};
use crate::settings::save_toml;
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "groups.toml";

mod tab_sets;
#[cfg(test)]
mod tests;

pub use tab_sets::{SavedChat, TabSet, TabSets};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub members: Vec<String>,
    pub is_favorite: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Organization {
    pub favorite_chats: BTreeSet<String>,
    pub groups: Vec<Group>,
    pub joined: Vec<PathBuf>,
}

impl Organization {
    pub fn load(launcher_dir: &Path) -> Organization {
        let read = |dir: &Path| -> Organization {
            fs::read_to_string(dir.join(FILE_NAME))
                .ok()
                .and_then(|text| toml::from_str(&text).ok())
                .unwrap_or_default()
        };
        let shared = find_shared_dir(launcher_dir);
        let mut organization = read(&shared);
        for other in list_launcher_dirs(launcher_dir) {
            if other != shared {
                organization.join_once(&other, read(&other));
            }
        }
        organization
    }

    pub(crate) fn join_once(&mut self, launcher_dir: &Path, other: Organization) {
        if self.joined.iter().any(|joined| joined == launcher_dir) {
            return;
        }
        self.joined.push(launcher_dir.to_path_buf());
        self.favorite_chats.extend(other.favorite_chats);
        for mut group in other.groups {
            group.members.retain(|id| self.group_of(id).is_none());
            let same = self.groups.iter_mut().find(|own| own.name == group.name);
            match same {
                Some(own) => own.members.extend(group.members),
                None => self.groups.push(group),
            }
        }
    }

    pub fn save(&self, launcher_dir: &Path) -> io::Result<()> {
        save_toml(&find_shared_dir(launcher_dir), FILE_NAME, self)
    }

    pub fn replace_chat_ids(&mut self, old_ids: &[String], new_id: &str) {
        for old_id in old_ids {
            if self.favorite_chats.remove(old_id) {
                self.favorite_chats.insert(new_id.to_string());
            }
            for member in self
                .groups
                .iter_mut()
                .flat_map(|group| group.members.iter_mut())
                .filter(|member| *member == old_id)
            {
                *member = new_id.to_string();
            }
        }
        if old_ids.is_empty() {
            return;
        }
        for group in &mut self.groups {
            let mut seen = HashSet::new();
            group.members.retain(|member| seen.insert(member.clone()));
        }
    }

    pub fn forget_missing(&mut self, known_ids: &HashSet<&str>) {
        self.favorite_chats
            .retain(|id| known_ids.contains(id.as_str()));
        for group in &mut self.groups {
            group.members.retain(|id| known_ids.contains(id.as_str()));
        }
        self.drop_empty_groups();
    }

    pub fn toggle_favorite_chat(&mut self, id: &str) {
        if !self.favorite_chats.remove(id) {
            self.favorite_chats.insert(id.to_string());
        }
    }

    pub fn toggle_favorite_group(&mut self, group_id: &str) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) {
            group.is_favorite = !group.is_favorite;
        }
    }

    pub fn group_of(&self, chat_id: &str) -> Option<&Group> {
        self.groups
            .iter()
            .find(|group| group.members.iter().any(|member| member == chat_id))
    }

    pub fn move_to_group(&mut self, chat_ids: &[String], name: &str) -> String {
        let group_id = self.find_or_create_group_id(name.trim());
        for group in self.groups.iter_mut().filter(|group| group.id != group_id) {
            group.members.retain(|member| !chat_ids.contains(member));
        }
        if let Some(target) = self.groups.iter_mut().find(|group| group.id == group_id) {
            add_members(target, chat_ids);
        }
        self.drop_empty_groups();
        group_id
    }

    pub fn rename_group(&mut self, group_id: &str, name: &str) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) {
            group.name = name.trim().to_string();
        }
    }

    pub fn remove_group(&mut self, group_id: &str) {
        self.groups.retain(|group| group.id != group_id);
    }

    fn find_or_create_group_id(&mut self, name: &str) -> String {
        if let Some(group) = self.groups.iter().find(|group| group.name == name) {
            return group.id.clone();
        }
        let id = self.unique_group_id(&now_millis().to_string());
        self.groups.push(Group {
            id: id.clone(),
            name: name.to_string(),
            members: Vec::new(),
            is_favorite: false,
        });
        id
    }

    fn unique_group_id(&self, base: &str) -> String {
        let mut candidate = base.to_string();
        let mut suffix = 2;
        while self.groups.iter().any(|group| group.id == candidate) {
            candidate = format!("{base}-{suffix}");
            suffix += 1;
        }
        candidate
    }

    fn drop_empty_groups(&mut self) {
        self.groups.retain(|group| !group.members.is_empty());
    }
}

fn add_members(group: &mut Group, chat_ids: &[String]) {
    for chat_id in chat_ids {
        if !group.members.contains(chat_id) {
            group.members.push(chat_id.clone());
        }
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
}
