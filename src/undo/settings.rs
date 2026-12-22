use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::folder::build_folder_key;
use super::store::find_undo_dir;
use crate::settings::save_toml;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UndoSettings {
    pub all_folders: bool,
    pub folders: Vec<String>,
}

impl UndoSettings {
    pub fn load(launcher_dir: &Path) -> UndoSettings {
        fs::read_to_string(find_undo_dir(launcher_dir).join("folders.toml"))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, launcher_dir: &Path) -> Result<(), String> {
        save_toml(&find_undo_dir(launcher_dir), "folders.toml", self)
            .map_err(|error| format!("Could not save the undo choice. {error}"))
    }

    pub fn is_on_for(&self, folder: &Path) -> bool {
        self.all_folders || self.has_folder(folder)
    }

    pub fn turn_on(&mut self, folder: &Path) {
        if self.has_folder(folder) {
            return;
        }
        self.folders.push(folder.to_string_lossy().into_owned());
    }

    pub fn turn_off(&mut self, folder: &Path) {
        let key = build_folder_key(folder);
        self.folders
            .retain(|known| build_folder_key(Path::new(known)) != key);
    }

    fn has_folder(&self, folder: &Path) -> bool {
        let key = build_folder_key(folder);
        self.folders
            .iter()
            .any(|known| build_folder_key(Path::new(known)) == key)
    }
}
