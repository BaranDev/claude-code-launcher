use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::find_shared_dir;
use crate::settings::save_toml;

const FILE_NAME: &str = "switch-request.toml";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwitchRequest {
    pub dir: Option<PathBuf>,
    pub asked_ms: i64,
}

impl SwitchRequest {
    pub fn read(launcher_dir: &Path) -> Option<SwitchRequest> {
        let text = fs::read_to_string(find_shared_dir(launcher_dir).join(FILE_NAME)).ok()?;
        toml::from_str(&text).ok()
    }

    pub fn save(&self, launcher_dir: &Path) -> Result<(), String> {
        save_toml(&find_shared_dir(launcher_dir), FILE_NAME, self)
            .map_err(|error| format!("could not ask the launcher to switch, {error}"))
    }
}
