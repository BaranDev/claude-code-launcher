use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Chat, find_leaf};
use crate::profiles::find_shared_dir;
use crate::settings::save_toml;

const FILE_NAME: &str = "moved-folders.toml";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct MovedFolders {
    folders: BTreeMap<String, String>,
}

fn load_moved(launcher_dir: &Path) -> MovedFolders {
    fs::read_to_string(find_shared_dir(launcher_dir).join(FILE_NAME))
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn remember_moved_folder(launcher_dir: &Path, old: &str, new: &str) -> io::Result<()> {
    let mut moved = load_moved(launcher_dir);
    moved.folders.insert(old.to_string(), new.to_string());
    save_toml(&find_shared_dir(launcher_dir), FILE_NAME, &moved)
}

pub fn follow_moved_folders(chats: &mut [Chat], launcher_dir: &Path) {
    let moved = load_moved(launcher_dir);
    if moved.folders.is_empty() {
        return;
    }
    for chat in chats {
        let Some(new) = moved.folders.get(&chat.dir) else {
            continue;
        };
        if Path::new(&chat.dir).is_dir() || !Path::new(new).is_dir() {
            continue;
        }
        chat.dir.clone_from(new);
        chat.leaf = find_leaf(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat_in(dir: &str) -> Chat {
        Chat {
            dir: dir.to_string(),
            leaf: find_leaf(dir),
            ..Chat::default()
        }
    }

    #[test]
    fn every_chat_of_a_moved_folder_follows_it() {
        let root = tempfile::tempdir().unwrap();
        let new = root.path().join("new-home");
        fs::create_dir(&new).unwrap();
        let (old, new) = ("Z:\\gone\\project", new.to_str().unwrap());
        remember_moved_folder(root.path(), old, new).unwrap();
        let mut chats = vec![chat_in(old), chat_in(old), chat_in("Z:\\other")];
        follow_moved_folders(&mut chats, root.path());
        assert_eq!(chats[0].dir, new);
        assert_eq!(chats[1].leaf, "new-home");
        assert_eq!(chats[2].dir, "Z:\\other");
    }

    #[test]
    fn a_folder_that_came_back_is_used_again() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = (root.path().join("old"), root.path().join("new"));
        fs::create_dir(&old).unwrap();
        fs::create_dir(&new).unwrap();
        let (old, new) = (old.to_str().unwrap(), new.to_str().unwrap());
        remember_moved_folder(root.path(), old, new).unwrap();
        let mut chats = vec![chat_in(old)];
        follow_moved_folders(&mut chats, root.path());
        assert_eq!(chats[0].dir, old);
    }
}
