use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::render_reference;

pub const SKILL_VERSION: &str = "2";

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
    let path = find_skill_dir(claude_dir).join("SKILL.md");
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

fn parse_version(version: &str) -> Option<Vec<u64>> {
    version
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

fn is_newer_than_ours(installed: &str) -> bool {
    let current = parse_version(env!("CARGO_PKG_VERSION"));
    parse_version(installed).is_some_and(|found| Some(found) > current)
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

fn write_skill_files(folder: &Path, launcher_exe: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    let files = [
        ("SKILL.md", render_skill(launcher_exe)),
        ("reference.md", render_reference()),
    ];
    for (name, text) in files {
        let path = folder.join(name);
        fs::write(&path, text)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn is_up_to_date(folder: &Path, launcher_exe: &Path) -> bool {
    let read = |name: &str| fs::read_to_string(folder.join(name)).ok();
    read("SKILL.md").as_deref() == Some(render_skill(launcher_exe).as_str())
        && read("reference.md").as_deref() == Some(render_reference().as_str())
}

pub fn install_skill(
    claude_dir: &Path,
    launcher_exe: &Path,
) -> Result<(PathBuf, SkillInstall), String> {
    let folder = find_skill_dir(claude_dir);
    let outcome = match read_skill_state(claude_dir) {
        SkillState::Missing => SkillInstall::Installed,
        SkillState::Theirs => return Ok((folder, SkillInstall::Current)),
        SkillState::Ours(version) if is_newer_than_ours(&version) => {
            return Ok((folder, SkillInstall::Current));
        }
        SkillState::Ours(_) if is_up_to_date(&folder, launcher_exe) => {
            return Ok((folder, SkillInstall::Current));
        }
        SkillState::Ours(_) => SkillInstall::Updated,
    };
    write_skill_files(&folder, launcher_exe)?;
    Ok((folder, outcome))
}

fn remove_file_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("could not remove {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

pub fn remove_skill(claude_dir: &Path) -> Result<bool, String> {
    if !matches!(read_skill_state(claude_dir), SkillState::Ours(_)) {
        return Ok(false);
    }
    let folder = find_skill_dir(claude_dir);
    remove_file_if_present(&folder.join("SKILL.md"))?;
    remove_file_if_present(&folder.join("reference.md"))?;
    let _ = fs::remove_dir(&folder);
    Ok(true)
}

pub fn build_skin_chat_args() -> Vec<OsString> {
    ["-n", "CCL Skin Creation", "/ccl-skin"]
        .into_iter()
        .map(OsString::from)
        .collect()
}
