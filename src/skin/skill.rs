use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::render_reference;
use crate::skills::plugin::{
    drop_empty_plugin, find_our_skill_dir, prepare_plugin, write_our_file,
};

pub const SKILL_VERSION: &str = "4";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillState {
    Missing,
    Ours(String),
    Theirs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillInstall {
    Installed,
    Updated,
    Current,
}

pub fn find_skill_dir(claude_dir: &Path) -> PathBuf {
    find_our_skill_dir(claude_dir, "create-ccl-skin")
}

fn find_old_skill_dir(claude_dir: &Path) -> PathBuf {
    claude_dir.join("skills").join("ccl-skin")
}

fn read_marker_version(line: &str) -> Option<String> {
    let version = line
        .trim()
        .strip_prefix("<!-- ccl-skin skill written by claude-launcher ")?
        .strip_suffix(" -->")?;
    Some(version.trim().to_string())
}

fn find_marker_line(text: &str) -> Option<&str> {
    let mut lines = text.lines();
    let first = lines.next()?;
    if first.trim() != "---" {
        return Some(first);
    }
    let mut rest = lines.skip_while(|line| line.trim() != "---");
    rest.next()?;
    rest.next()
}

pub fn read_skill_state(claude_dir: &Path) -> SkillState {
    read_state_of(&find_skill_dir(claude_dir))
}

fn read_state_of(folder: &Path) -> SkillState {
    let path = folder.join("SKILL.md");
    let Ok(text) = fs::read_to_string(&path) else {
        return match path.exists() {
            true => SkillState::Theirs,
            false => SkillState::Missing,
        };
    };
    match find_marker_line(&text).and_then(read_marker_version) {
        Some(version) => SkillState::Ours(version),
        None => SkillState::Theirs,
    }
}

fn quote_for_sh(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

fn quote_for_powershell(path: &str) -> String {
    format!("'{}'", path.replace('\'', "''"))
}

pub fn render_skill(launcher_exe: &Path) -> String {
    let path = launcher_exe.display().to_string();
    include_str!("skill/SKILL.md.txt")
        .replace("{skill_version}", SKILL_VERSION)
        .replace("{version}", env!("CARGO_PKG_VERSION"))
        .replace("{launcher_sh}", &quote_for_sh(&path))
        .replace("{launcher_ps}", &quote_for_powershell(&path))
        .replace("{launcher}", &path)
}

fn write_skill_files(claude_dir: &Path, launcher_exe: &Path) -> Result<PathBuf, String> {
    prepare_plugin(claude_dir)?;
    let folder = find_skill_dir(claude_dir);
    let files = [
        ("reference.md", render_reference()),
        ("SKILL.md", render_skill(launcher_exe)),
    ];
    for (name, text) in files {
        write_our_file(&folder.join(name), &text)?;
    }
    remove_skill_in(&find_old_skill_dir(claude_dir))?;
    Ok(folder)
}

fn read_skill_version(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join("SKILL.md")).ok()?;
    let frontmatter = text.strip_prefix("---")?.split("\n---").next()?;
    let value = frontmatter
        .lines()
        .find_map(|line| line.trim().strip_prefix("version:"))?;
    Some(value.trim().trim_matches('"').to_string())
}

fn has_only_old_skill(claude_dir: &Path) -> bool {
    let old = read_state_of(&find_old_skill_dir(claude_dir));
    read_skill_state(claude_dir) == SkillState::Missing && matches!(old, SkillState::Ours(_))
}

pub fn has_skill_update(claude_dir: &Path) -> bool {
    let version = read_skill_version(&find_skill_dir(claude_dir));
    match read_skill_state(claude_dir) {
        SkillState::Missing => has_only_old_skill(claude_dir),
        SkillState::Ours(_) => version.as_deref() != Some(SKILL_VERSION),
        SkillState::Theirs => false,
    }
}

pub fn install_skill(
    claude_dir: &Path,
    launcher_exe: &Path,
) -> Result<(PathBuf, SkillInstall), String> {
    let folder = find_skill_dir(claude_dir);
    let outcome = match read_skill_state(claude_dir) {
        SkillState::Missing if !has_skill_update(claude_dir) => SkillInstall::Installed,
        SkillState::Theirs => return Ok((folder, SkillInstall::Current)),
        SkillState::Ours(_) if !has_skill_update(claude_dir) => {
            return Ok((folder, SkillInstall::Current));
        }
        SkillState::Missing | SkillState::Ours(_) => SkillInstall::Updated,
    };
    let folder = write_skill_files(claude_dir, launcher_exe)?;
    Ok((folder, outcome))
}

pub fn replace_skill(
    claude_dir: &Path,
    launcher_exe: &Path,
) -> Result<(PathBuf, SkillInstall), String> {
    let folder = write_skill_files(claude_dir, launcher_exe)?;
    Ok((folder, SkillInstall::Updated))
}

fn remove_file_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("could not remove {}, {error}", path.display()))
        }
        _ => Ok(()),
    }
}

fn remove_skill_in(folder: &Path) -> Result<bool, String> {
    if !matches!(read_state_of(folder), SkillState::Ours(_)) {
        return Ok(false);
    }
    remove_file_if_present(&folder.join("SKILL.md"))?;
    remove_file_if_present(&folder.join("reference.md"))?;
    let _ = fs::remove_dir(folder);
    Ok(true)
}

pub fn remove_skill(claude_dir: &Path) -> Result<bool, String> {
    let had_old = remove_skill_in(&find_old_skill_dir(claude_dir))?;
    let had_new = remove_skill_in(&find_skill_dir(claude_dir))?;
    drop_empty_plugin(claude_dir);
    Ok(had_old || had_new)
}

pub fn list_our_skill_folders(claude_dir: &Path) -> Vec<PathBuf> {
    let mut folders = vec![find_old_skill_dir(claude_dir), find_skill_dir(claude_dir)];
    folders.retain(|folder| matches!(read_state_of(folder), SkillState::Ours(_)));
    folders
}

pub fn build_skin_chat_args(claude_dir: &Path) -> Vec<OsString> {
    let command = match has_only_old_skill(claude_dir) {
        true => "/ccl-skin",
        false => "/ccl:create-ccl-skin",
    };
    ["-n", "CCL Skin Creation", command]
        .into_iter()
        .map(OsString::from)
        .collect()
}
