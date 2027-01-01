use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod apply;
mod checklist;
mod collect;
mod folders;
pub(crate) mod merge;
mod names;
mod open;
mod secrets;
mod tar;
mod unpack;
mod write;

pub use apply::{UnpackReport, apply_unpack, remove_old_backups};
pub use checklist::{build_checklist, name_item};
pub use collect::plan_pack;
pub use folders::is_network_path;
pub use open::read_manifest;
pub use unpack::{Change, UnpackItem, UnpackPlan, plan_unpack};
pub use write::write_pack;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackWhat {
    Setup,
    SetupAndChats(Vec<String>),
    Everything,
    OneChat(String),
}

#[derive(Clone, Debug)]
pub struct PackSource {
    pub claude_dir: PathBuf,
    pub launcher_dir: PathBuf,
    pub claude_json: PathBuf,
    pub home: PathBuf,
}

impl PackSource {
    pub fn find(
        claude_dir: &Path,
        launcher_dir: &Path,
        home: &Path,
        has_config_dir_variable: bool,
    ) -> PackSource {
        let json_folder = match has_config_dir_variable {
            true => claude_dir,
            false => home,
        };
        PackSource {
            claude_dir: claude_dir.to_path_buf(),
            launcher_dir: launcher_dir.to_path_buf(),
            claude_json: json_folder.join(".claude.json"),
            home: home.to_path_buf(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum PackContent {
    Disk(PathBuf),
    Bytes(Vec<u8>),
}

#[derive(Clone, Debug)]
pub struct PackFile {
    pub name: String,
    pub size: u64,
    pub content: PackContent,
}

#[derive(Clone, Debug, Default)]
pub struct PackPlan {
    pub files: Vec<PackFile>,
    pub total_bytes: u64,
    pub blanked: Vec<String>,
    pub skipped_links: Vec<String>,
    pub chat_count: usize,
    pub plugins: Vec<String>,
    pub project_folders: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub format_version: u32,
    pub launcher_version: String,
    pub source_os: String,
    pub source_home: String,
    pub contents: Vec<String>,
    pub blanked_keys: Vec<String>,
    pub plugins: Vec<String>,
    pub project_folders: Vec<String>,
    pub chat_count: usize,
}
