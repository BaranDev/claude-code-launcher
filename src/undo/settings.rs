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
    pub folders_off: Vec<String>,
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
        match self.all_folders {
            true => !holds_folder(&self.folders_off, folder),
            false => holds_folder(&self.folders, folder),
        }
    }

    pub fn turn_on(&mut self, folder: &Path) {
        remove_folder(&mut self.folders_off, folder);
        if !holds_folder(&self.folders, folder) {
            self.folders.push(folder.to_string_lossy().into_owned());
        }
    }

    pub fn turn_off(&mut self, folder: &Path) {
        remove_folder(&mut self.folders, folder);
        if self.all_folders && !holds_folder(&self.folders_off, folder) {
            self.folders_off.push(folder.to_string_lossy().into_owned());
        }
    }
}

fn holds_folder(folders: &[String], folder: &Path) -> bool {
    let key = build_folder_key(folder);
    folders
        .iter()
        .any(|known| build_folder_key(Path::new(known)) == key)
}

fn remove_folder(folders: &mut Vec<String>, folder: &Path) {
    let key = build_folder_key(folder);
    folders.retain(|known| build_folder_key(Path::new(known)) != key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_folder_can_be_turned_off_while_the_others_stay_on() {
        let root = tempfile::tempdir().unwrap();
        let (left, right) = (root.path().join("left"), root.path().join("right"));
        fs::create_dir_all(&left).unwrap();
        fs::create_dir_all(&right).unwrap();
        let mut settings = UndoSettings {
            all_folders: true,
            ..UndoSettings::default()
        };
        settings.turn_off(&left);
        assert!(!settings.is_on_for(&left));
        assert!(settings.is_on_for(&right));
        settings.turn_on(&left);
        assert!(settings.is_on_for(&left));
    }
}
