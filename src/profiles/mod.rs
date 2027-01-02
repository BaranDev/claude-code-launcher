use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::app::{find_home_dir, find_main_claude_dir};
use crate::settings::save_toml;

pub mod choose;
pub mod own_settings;
pub mod shared_setup;
pub mod switch_request;

#[cfg(test)]
mod tests;

static CHOSEN_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);
static HAS_LEFT_AT_LIMIT: AtomicBool = AtomicBool::new(false);
const FILE_NAME: &str = "profiles.toml";
pub const MAIN_NAME: &str = "Main";
const FIRST_NAME: &str = "First account";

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
    pub main: Option<String>,
    pub first_name: Option<String>,
    pub last_chosen: Option<PathBuf>,
    pub switch_at: SwitchPoints,
    pub same_setup: Vec<PathBuf>,
    pub own_setup: Vec<PathBuf>,
    pub others: Vec<Profile>,
    pub folders: Vec<FolderRule>,
}

pub fn find_chosen_dir() -> Option<PathBuf> {
    CHOSEN_DIR.read().ok()?.clone()
}

pub fn find_first_dir() -> Option<PathBuf> {
    let here = find_main_claude_dir()?;
    let usual = find_home_dir().map(|home| home.join(".claude"));
    let knows_here = |usual: &PathBuf| {
        let known = Profiles::load(&usual.join("launcher")).others;
        known.iter().any(|profile| profile.dir == here)
    };
    Some(usual.filter(knows_here).unwrap_or(here))
}

pub fn list_known_accounts() -> Vec<Profile> {
    find_first_dir().map_or_else(Vec::new, |first_dir| {
        Profiles::load(&first_dir.join("launcher")).list_all(&first_dir)
    })
}

pub fn list_launcher_dirs(launcher_dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = list_known_accounts()
        .into_iter()
        .map(|profile| profile.dir.join("launcher"))
        .collect();
    let is_account = all.iter().any(|known| known == launcher_dir);
    all.retain(|known| is_account && known != launcher_dir);
    all.insert(0, launcher_dir.to_path_buf());
    all
}

pub fn list_account_dirs(launcher_dir: &Path) -> Vec<PathBuf> {
    let launcher_dirs = list_launcher_dirs(launcher_dir).into_iter();
    launcher_dirs
        .filter_map(|known| known.parent().map(Path::to_path_buf))
        .collect()
}

pub fn find_shared_dir(launcher_dir: &Path) -> PathBuf {
    let has_others = list_launcher_dirs(launcher_dir).len() > 1;
    find_first_dir()
        .filter(|_| has_others)
        .map_or_else(|| launcher_dir.to_path_buf(), |dir| dir.join("launcher"))
}

pub fn find_next_account(launcher_dir: &Path) -> Option<(String, Profile)> {
    let mut all = list_known_accounts();
    let open = all
        .iter()
        .position(|profile| profile.dir.join("launcher") == launcher_dir)?;
    all.rotate_left(open);
    (all.len() > 1).then(|| (all[0].name.clone(), all.swap_remove(1)))
}

pub fn find_open_name(launcher_dir: &Path) -> String {
    list_known_accounts()
        .into_iter()
        .find(|profile| profile.dir.join("launcher") == launcher_dir)
        .map_or_else(|| MAIN_NAME.to_string(), |profile| profile.name)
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

fn change_saved(change: impl FnOnce(&mut Profiles)) -> Result<(), String> {
    let Some(launcher_dir) = find_first_dir().map(|first| first.join("launcher")) else {
        return Ok(());
    };
    let known = Profiles::load(&launcher_dir);
    let mut profiles = known.clone();
    change(&mut profiles);
    if known.others.is_empty() || profiles == known {
        return Ok(());
    }
    profiles.save(&launcher_dir)
}

pub fn remember_choice(dir: &Path) -> Result<(), String> {
    change_saved(|profiles| profiles.last_chosen = Some(dir.to_path_buf()))
}

pub fn remember_setup_choice(dir: &Path, is_shared: bool) -> Result<(), String> {
    change_saved(|profiles| profiles.set_shares_setup(dir, is_shared))
}

pub fn turn_off_auto_switch() -> Result<(), String> {
    change_saved(Profiles::stop_auto_switch)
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
        let first = Profile {
            name: self.find_first_name(),
            dir: main_claude_dir.to_path_buf(),
        };
        let mut all = vec![first];
        all.extend(self.others.iter().cloned());
        all.sort_by_key(|profile| self.main.as_ref() != Some(&profile.name));
        all
    }

    fn has_other_main(&self) -> bool {
        let is_main = |profile: &Profile| self.main.as_ref() == Some(&profile.name);
        self.others.iter().any(is_main)
    }

    fn find_first_name(&self) -> String {
        let fallback = match self.has_other_main() {
            true => FIRST_NAME,
            false => MAIN_NAME,
        };
        self.first_name
            .clone()
            .unwrap_or_else(|| fallback.to_string())
    }

    pub fn find_main_profile(&self, main_claude_dir: &Path) -> Profile {
        self.list_all(main_claude_dir).swap_remove(0)
    }

    pub fn find_last_chosen(&self, main_claude_dir: &Path) -> Profile {
        let mut all = self.list_all(main_claude_dir);
        let is_last = |profile: &Profile| self.last_chosen.as_ref() == Some(&profile.dir);
        let place = all.iter().position(is_last).unwrap_or(0);
        all.swap_remove(place)
    }

    pub fn shares_setup(&self, dir: &Path) -> Option<bool> {
        let has = |list: &[PathBuf]| list.iter().any(|known| known == dir);
        (has(&self.same_setup) || has(&self.own_setup)).then(|| has(&self.same_setup))
    }

    pub fn set_shares_setup(&mut self, dir: &Path, is_shared: bool) {
        self.same_setup.retain(|known| known != dir);
        self.own_setup.retain(|known| known != dir);
        match is_shared {
            true => self.same_setup.push(dir.to_path_buf()),
            false => self.own_setup.push(dir.to_path_buf()),
        }
    }

    fn stop_auto_switch(&mut self) {
        if self.at_limit == AtLimit::Switch {
            self.at_limit = AtLimit::Ask;
        }
    }

    fn rename_in_rules(&mut self, old: &str, new: &str) {
        for rule in &mut self.folders {
            if rule.profile == old {
                rule.profile = new.to_string();
            }
        }
    }

    pub fn set_main(&mut self, name: &str) {
        let old_first_name = self.find_first_name();
        let is_other = self.others.iter().any(|profile| profile.name == name);
        self.main = is_other.then(|| name.to_string());
        let first_name = self.find_first_name();
        self.rename_in_rules(&old_first_name, &first_name);
    }

    fn is_name_free(&self, name: &str) -> bool {
        let slug = build_slug(name);
        let mut others = self.others.iter();
        !slug.is_empty()
            && slug != build_slug(MAIN_NAME)
            && slug != build_slug(FIRST_NAME)
            && slug != build_slug(&self.find_first_name())
            && !others.any(|other| build_slug(&other.name) == slug)
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        let is_first = old == self.find_first_name();
        let goes_back_to_main = is_first && new == MAIN_NAME && !self.has_other_main();
        let keeps_slug = build_slug(old) == build_slug(new) && !build_slug(new).is_empty();
        if !(goes_back_to_main || keeps_slug || self.is_name_free(new)) {
            return Err(format!("choose another name than {new}"));
        }
        match self.others.iter_mut().find(|other| other.name == old) {
            Some(profile) => profile.name = new.to_string(),
            None => self.first_name = (!goes_back_to_main).then(|| new.to_string()),
        }
        if self.main.as_deref() == Some(old) {
            self.main = Some(new.to_string());
        }
        self.rename_in_rules(old, new);
        Ok(())
    }

    pub fn find_name_of(&self, claude_dir: &Path) -> String {
        self.others
            .iter()
            .find(|profile| profile.dir == claude_dir)
            .map_or_else(|| self.find_first_name(), |profile| profile.name.clone())
    }

    pub fn find_new_dir(&self, name: &str, home: &Path) -> PathBuf {
        home.join(format!(".claude-{}", build_slug(name)))
    }

    pub fn add(&mut self, name: &str, home: &Path) -> Result<Profile, String> {
        let dir = self.find_new_dir(name, home);
        let is_folder_used = self.others.iter().any(|other| other.dir == dir);
        if is_folder_used || !self.is_name_free(name) {
            return Err(format!("choose another name than {name}"));
        }
        fs::create_dir_all(&dir)
            .map_err(|error| format!("could not create {}, {error}", dir.display()))?;
        let profile = Profile {
            name: name.to_string(),
            dir,
        };
        self.others.push(profile.clone());
        Ok(profile)
    }

    pub fn forget(&mut self, name: &str) {
        self.folders.retain(|rule| rule.profile != name);
        if self.main.as_deref() == Some(name) {
            self.set_main(MAIN_NAME);
        }
        self.others.retain(|profile| profile.name != name);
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

#[derive(PartialEq)]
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

fn copy_helper_files(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_helper_files(&entry.path(), &target)?;
            continue;
        }
        let known_length = fs::metadata(&target).ok().map(|known| known.len());
        if known_length < Some(entry.metadata()?.len()) {
            fs::create_dir_all(to)?;
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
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
    let relation = match target.is_file() {
        true => compare_transcripts(transcript, &target).map_err(describe)?,
        false => Relation::TargetIsOlder,
    };
    if relation == Relation::Different {
        return Err(format!(
            "this chat went on in {} too, open it there",
            profile.name
        ));
    }
    let _ = copy_helper_files(&transcript.with_extension(""), &target.with_extension(""));
    if relation == Relation::TargetIsNewer {
        return Ok(());
    }
    fs::create_dir_all(&target_dir).map_err(describe)?;
    fs::copy(transcript, target).map(|_| ()).map_err(describe)
}
