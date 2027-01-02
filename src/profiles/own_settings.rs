use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{Profile, Profiles};
use crate::chats::retention::{KeepSource, raise_keep_days, read_keep_limit};
use crate::settings::Settings;

#[cfg(test)]
#[path = "own_settings_tests.rs"]
mod tests;

pub fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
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

fn load_settings(claude_dir: &Path) -> Settings {
    Settings::load(&claude_dir.join("launcher"), claude_dir)
}

fn save_settings(settings: &Settings, claude_dir: &Path) -> Result<(), String> {
    settings
        .save(&claude_dir.join("launcher"))
        .map_err(|error| format!("could not save the settings, {error}"))
}

pub fn is_settled(claude_dir: &Path) -> bool {
    load_settings(claude_dir).account_settled
}

pub fn has_settings(claude_dir: &Path) -> bool {
    claude_dir.join("launcher").join("settings.toml").is_file()
}

pub fn mark_settled(claude_dir: &Path) -> Result<(), String> {
    let settings = Settings {
        account_settled: true,
        ..load_settings(claude_dir)
    };
    save_settings(&settings, claude_dir)
}

pub fn copy_settings(main_dir: &Path, dir: &Path) -> Result<(), String> {
    let skins = main_dir.join("launcher").join("skins");
    if skins.is_dir() {
        copy_folder(&skins, &dir.join("launcher").join("skins"))
            .map_err(|error| format!("could not copy the skins, {error}"))?;
    }
    let settings = Settings {
        account_settled: true,
        added_title_env: load_settings(dir).added_title_env,
        ..load_settings(main_dir)
    };
    save_settings(&settings, dir)?;
    let main = read_keep_limit(main_dir);
    match main.source == KeepSource::User && main.days > read_keep_limit(dir).days {
        true => raise_keep_days(dir, main.days),
        false => Ok(()),
    }
}

pub fn start_own_settings(main_dir: &Path, dir: &Path) -> Result<(), String> {
    if has_settings(dir) {
        return mark_settled(dir);
    }
    let main = load_settings(main_dir);
    let settings = Settings {
        account_settled: true,
        welcome_done: main.welcome_done,
        last_run_version: main.last_run_version,
        star_prompt_done: main.star_prompt_done,
        keep_prompt_done: true,
        manager_intro_done: main.manager_intro_done,
        terminal_tip_done: main.terminal_tip_done,
        ccl_wanted: main.ccl_wanted,
        ..Settings::default()
    };
    save_settings(&settings, dir)
}

pub fn loses_old_chats(claude_dir: &Path) -> bool {
    read_keep_limit(claude_dir).source == KeepSource::Default
}

pub fn list_accounts_to_protect(profiles: &Profiles, main_dir: &Path) -> Vec<Profile> {
    let main = read_keep_limit(main_dir);
    if main.source != KeepSource::User || main.days <= 30 {
        return Vec::new();
    }
    let is_open_question = |dir: &PathBuf| dir.is_dir() && loses_old_chats(dir) && !is_settled(dir);
    profiles
        .others
        .iter()
        .filter(|profile| is_open_question(&profile.dir))
        .cloned()
        .collect()
}
