use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::render_reference;

pub const SKILL_VERSION: &str = "3";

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

fn read_skill_version(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join("SKILL.md")).ok()?;
    let frontmatter = text.strip_prefix("---")?.split("\n---").next()?;
    let value = frontmatter
        .lines()
        .find_map(|line| line.trim().strip_prefix("version:"))?;
    Some(value.trim().trim_matches('"').to_string())
}

pub fn install_skill(
    claude_dir: &Path,
    launcher_exe: &Path,
) -> Result<(PathBuf, SkillInstall), String> {
    let folder = find_skill_dir(claude_dir);
    let outcome = match read_skill_state(claude_dir) {
        SkillState::Missing => SkillInstall::Installed,
        SkillState::Theirs => return Ok((folder, SkillInstall::Current)),
        SkillState::Ours(_) if read_skill_version(&folder).as_deref() == Some(SKILL_VERSION) => {
            return Ok((folder, SkillInstall::Current));
        }
        SkillState::Ours(_) => SkillInstall::Updated,
    };
    write_skill_files(&folder, launcher_exe)?;
    Ok((folder, outcome))
}

pub fn replace_skill(
    claude_dir: &Path,
    launcher_exe: &Path,
) -> Result<(PathBuf, SkillInstall), String> {
    let folder = find_skill_dir(claude_dir);
    write_skill_files(&folder, launcher_exe)?;
    Ok((folder, SkillInstall::Updated))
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
