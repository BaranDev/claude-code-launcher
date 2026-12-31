use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::app::find_main_claude_dir;
use crate::settings::save_toml;

pub mod choose;

#[cfg(test)]
mod tests;

static CHOSEN_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);
static HAS_LEFT_AT_LIMIT: AtomicBool = AtomicBool::new(false);
const FILE_NAME: &str = "profiles.toml";
pub const MAIN_NAME: &str = "Main";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AtLimit {
    Stay,
    #[default]
    Ask,
    Switch,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub dir: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderRule {
    pub folder: PathBuf,
    pub profile: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwitchPoints {
    pub five_hour_percent: u8,
    pub seven_day_percent: u8,
}

impl Default for SwitchPoints {
    fn default() -> SwitchPoints {
        SwitchPoints {
            five_hour_percent: 99,
            seven_day_percent: 99,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profiles {
    pub at_limit: AtLimit,
    pub switch_at: SwitchPoints,
    pub others: Vec<Profile>,
    pub folders: Vec<FolderRule>,
}

pub fn find_chosen_dir() -> Option<PathBuf> {
    CHOSEN_DIR.read().ok()?.clone()
}

pub fn has_own_config_dir() -> bool {
    find_chosen_dir().is_some() || std::env::var_os("CLAUDE_CONFIG_DIR").is_some()
}

pub fn find_config_env(dir: &Path) -> Option<PathBuf> {
    let is_plain_main = std::env::var_os("CLAUDE_CONFIG_DIR").is_none()
        && find_main_claude_dir().is_some_and(|main| main == dir);
    (!is_plain_main).then(|| dir.to_path_buf())
}

pub fn has_left_at_limit() -> bool {
    HAS_LEFT_AT_LIMIT.load(Ordering::SeqCst)
}

pub fn remember_leaving_at_limit(has_left: bool) {
    HAS_LEFT_AT_LIMIT.store(has_left, Ordering::SeqCst);
}

pub fn use_config_dir(dir: Option<PathBuf>) {
    if let Ok(mut chosen) = CHOSEN_DIR.write() {
        *chosen = dir;
    }
}

fn build_slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|letter| match letter.is_ascii_alphanumeric() {
            true => letter.to_ascii_lowercase(),
            false => '-',
        })
        .collect();
    slug.trim_matches('-').to_string()
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let target = to.join(entry.file_name());
        match entry.file_type()?.is_dir() {
            true => copy_folder(&entry.path(), &target)?,
            false => fs::copy(entry.path(), target).map(|_| ())?,
        }
    }
    Ok(())
}

fn copy_look(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let settings = from.join("settings.toml");
    if settings.is_file() {
        fs::copy(settings, to.join("settings.toml"))?;
    }
    let skins = from.join("skins");
    match skins.is_dir() {
        true => copy_folder(&skins, &to.join("skins")),
        false => Ok(()),
    }
}

impl Profiles {
    pub fn load(main_launcher_dir: &Path) -> Profiles {
        fs::read_to_string(main_launcher_dir.join(FILE_NAME))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, main_launcher_dir: &Path) -> Result<(), String> {
        save_toml(main_launcher_dir, FILE_NAME, self)
            .map_err(|error| format!("could not save profiles, {error}"))
    }

    pub fn list_all(&self, main_claude_dir: &Path) -> Vec<Profile> {
        let main = Profile {
            name: MAIN_NAME.to_string(),
            dir: main_claude_dir.to_path_buf(),
        };
        std::iter::once(main)
            .chain(self.others.iter().cloned())
            .collect()
    }

    pub fn find_name_of(&self, claude_dir: &Path) -> String {
        self.others
            .iter()
            .find(|profile| profile.dir == claude_dir)
            .map_or_else(|| MAIN_NAME.to_string(), |profile| profile.name.clone())
    }

    pub fn find_new_dir(&self, name: &str, home: &Path) -> PathBuf {
        home.join(format!(".claude-{}", build_slug(name)))
    }

    pub fn add(
        &mut self,
        name: &str,
        home: &Path,
        main_launcher_dir: &Path,
    ) -> Result<Profile, String> {
        let slug = build_slug(name);
        let is_taken = name.eq_ignore_ascii_case(MAIN_NAME)
            || self
                .others
                .iter()
                .any(|other| build_slug(&other.name) == slug);
        if slug.is_empty() || is_taken {
            return Err(format!("choose another name than {name}"));
        }
        let dir = self.find_new_dir(name, home);
        copy_look(main_launcher_dir, &dir.join("launcher"))
            .map_err(|error| format!("could not create {}, {error}", dir.display()))?;
        let profile = Profile {
            name: name.to_string(),
            dir,
        };
        self.others.push(profile.clone());
        Ok(profile)
    }

    pub fn forget(&mut self, name: &str) {
        self.others.retain(|profile| profile.name != name);
        self.folders.retain(|rule| rule.profile != name);
    }

    pub fn set_folder_rule(&mut self, folder: &Path, profile: Option<&str>) {
        self.folders.retain(|rule| rule.folder != folder);
        if let Some(profile) = profile {
            self.folders.push(FolderRule {
                folder: folder.to_path_buf(),
                profile: profile.to_string(),
            });
        }
    }
}

enum Relation {
    TargetIsNewer,
    TargetIsOlder,
    Different,
}

fn compare_transcripts(source: &Path, target: &Path) -> io::Result<Relation> {
    let mut source = BufReader::new(fs::File::open(source)?);
    let mut target = BufReader::new(fs::File::open(target)?);
    loop {
        let (left, right) = (source.fill_buf()?, target.fill_buf()?);
        let shared = left.len().min(right.len());
        if left[..shared] != right[..shared] {
            return Ok(Relation::Different);
        }
        if shared == 0 {
            return Ok(match left.is_empty() {
                true => Relation::TargetIsNewer,
                false => Relation::TargetIsOlder,
            });
        }
        source.consume(shared);
        target.consume(shared);
    }
}

pub fn copy_chat_to(transcript: &Path, profile: &Profile) -> Result<(), String> {
    let describe = |error: io::Error| format!("could not copy the chat, {error}");
    let (Some(file), Some(folder)) = (
        transcript.file_name(),
        transcript.parent().and_then(Path::file_name),
    ) else {
        return Err("this chat has no file to copy".to_string());
    };
    let target_dir = profile.dir.join("projects").join(folder);
    let target = target_dir.join(file);
    if target.is_file() {
        let relation = compare_transcripts(transcript, &target).map_err(describe)?;
        match relation {
            Relation::TargetIsNewer => return Ok(()),
            Relation::TargetIsOlder => {}
            Relation::Different => {
                return Err(format!(
                    "this chat went on in {} too, open it there",
                    profile.name
                ));
            }
        }
    }
    fs::create_dir_all(&target_dir).map_err(describe)?;
    fs::copy(transcript, target).map(|_| ()).map_err(describe)
}
