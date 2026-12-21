use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::find_hooks_file;
use super::global::is_launcher_hook_command;

fn is_cargo_build(exe: &Path) -> bool {
    exe.ancestors()
        .skip(1)
        .take(3)
        .any(|folder| folder.join(".rustc_info.json").is_file())
}

fn read_hook_exe(hooks_file: &Path) -> Option<PathBuf> {
    let settings: Value = serde_json::from_str(&fs::read_to_string(hooks_file).ok()?).ok()?;
    let command = settings["hooks"]["SessionStart"]
        .as_array()?
        .iter()
        .filter_map(|group| group["hooks"].as_array())
        .flatten()
        .filter_map(|hook| hook["command"].as_str())
        .find(|command| is_launcher_hook_command(command))?;
    let exe = command.strip_prefix('"')?.strip_suffix("\" hook")?;
    Some(match cfg!(windows) {
        true => PathBuf::from(exe.replace('/', "\\")),
        false => PathBuf::from(exe),
    })
}

pub fn find_exe_to_keep(
    current_exe: &Path,
    launcher_dir: &Path,
    claude_dir: &Path,
) -> Option<PathBuf> {
    if !is_cargo_build(current_exe) {
        return None;
    }
    [
        find_hooks_file(launcher_dir),
        claude_dir.join("settings.json"),
    ]
    .iter()
    .filter_map(|file| read_hook_exe(file))
    .find(|exe| exe.is_file() && !is_cargo_build(exe))
}
