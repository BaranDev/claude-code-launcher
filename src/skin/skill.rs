use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::render_reference;

const TEMPLATE: &str = include_str!("skill/SKILL.md.txt");
const MARKER_START: &str = "<!-- ccl-skin skill written by claude-launcher ";
const MARKER_END: &str = " -->";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillState {
    Missing,
    Ours(String),
    Theirs,
}

pub fn find_skill_dir(claude_dir: &Path) -> PathBuf {
    claude_dir.join("skills").join("ccl-skin")
}

fn read_marker_version(line: &str) -> Option<String> {
    let version = line
        .trim()
        .strip_prefix(MARKER_START)?
        .strip_suffix(MARKER_END)?;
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

pub fn render_skill(launcher_exe: &Path) -> String {
    TEMPLATE
        .replace("{version}", env!("CARGO_PKG_VERSION"))
        .replace("{launcher}", &launcher_exe.display().to_string())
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

pub fn install_skill(claude_dir: &Path, launcher_exe: &Path) -> Result<PathBuf, String> {
    let folder = find_skill_dir(claude_dir);
    match read_skill_state(claude_dir) {
        SkillState::Theirs => Ok(folder),
        SkillState::Ours(version) if is_newer_than_ours(&version) => Ok(folder),
        SkillState::Missing | SkillState::Ours(_) => {
            write_skill_files(&folder, launcher_exe)?;
            Ok(folder)
        }
    }
}

pub fn remove_skill(claude_dir: &Path) -> bool {
    if !matches!(read_skill_state(claude_dir), SkillState::Ours(_)) {
        return false;
    }
    let folder = find_skill_dir(claude_dir);
    let is_removed = fs::remove_file(folder.join("SKILL.md")).is_ok();
    let _ = fs::remove_file(folder.join("reference.md"));
    let _ = fs::remove_dir(&folder);
    is_removed
}

pub fn build_skin_chat_args() -> Vec<OsString> {
    ["-n", "CCL Skin Creation", "/ccl-skin"]
        .into_iter()
        .map(OsString::from)
        .collect()
}
