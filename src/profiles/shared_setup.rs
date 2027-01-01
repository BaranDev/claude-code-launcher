use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Profiles, find_first_dir};
use crate::log::log_event;
use crate::pack::merge::{read_local_json, set_key};
use crate::setup::claude_settings::{find_settings_file, save_changed_settings};

#[cfg(test)]
#[path = "shared_setup_tests.rs"]
mod tests;

type Leaves = BTreeMap<Vec<String>, Value>;
type Taken = BTreeMap<String, u64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Nothing,
    Take,
    Remove,
}

fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn decide(taken: &mut Taken, name: String, main: Option<u64>, here: Option<u64>) -> Move {
    let last = taken.get(&name).copied();
    if main == here {
        match main {
            Some(main) => taken.insert(name, main),
            None => taken.remove(&name),
        };
        return Move::Nothing;
    }
    if here != last {
        return Move::Nothing;
    }
    match main {
        Some(main) => {
            taken.insert(name, main);
            Move::Take
        }
        None => {
            taken.remove(&name);
            Move::Remove
        }
    }
}

fn list_leaves(value: &Value, path: &mut Vec<String>, found: &mut Leaves) {
    let Some(map) = value.as_object() else {
        found.insert(path.clone(), value.clone());
        return;
    };
    for (key, inner) in map {
        path.push(key.clone());
        list_leaves(inner, path, found);
        path.pop();
    }
}

fn is_shared_setting(path: &[String], _: &Value) -> bool {
    path[0] != "cleanupPeriodDays"
}

fn is_shared_in_claude_json(path: &[String], value: &Value) -> bool {
    let keys: Vec<&str> = path.iter().map(String::as_str).collect();
    match keys.as_slice() {
        ["mcpServers", ..] | ["projects", _, "mcpServers", ..] => true,
        ["projects", _, "hasTrustDialogAccepted"] => *value == Value::Bool(true),
        _ => false,
    }
}

fn remove_key(root: &mut Value, path: &[String]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let parent = parents
        .iter()
        .try_fold(root, |node, key| node.get_mut(key.as_str()));
    if let Some(map) = parent.and_then(Value::as_object_mut) {
        map.shift_remove(last);
    }
}

fn share_json(
    (main_file, file): (&Path, &Path),
    label: &str,
    is_shared: fn(&[String], &Value) -> bool,
    taken: &mut Taken,
) -> Result<(), String> {
    let before = read_local_json(file)?;
    let list = |value: &Value| {
        let mut leaves = Leaves::new();
        list_leaves(value, &mut Vec::new(), &mut leaves);
        leaves.retain(|path, value| !path.is_empty() && is_shared(path, value));
        leaves
    };
    let (main, here) = (list(&read_local_json(main_file)?), list(&before));
    let mut after = before.clone();
    let build_name = |path: &[String]| format!("{label}\n{}", path.join("\n"));
    let read_digest = |leaves: &Leaves, path: &[String]| {
        leaves
            .get(path)
            .map(|value| digest(value.to_string().as_bytes()))
    };
    let mut paths: Vec<&Vec<String>> = main.keys().chain(here.keys()).collect();
    paths.sort();
    paths.dedup();
    for path in paths {
        let sides = (read_digest(&main, path), read_digest(&here, path));
        match decide(taken, build_name(path), sides.0, sides.1) {
            Move::Nothing => {}
            Move::Take => {
                set_key(&mut after, path, main[path].clone());
            }
            Move::Remove => remove_key(&mut after, path),
        }
    }
    let known = file.is_file().then_some(&before);
    match after == before {
        true => Ok(()),
        false => save_changed_settings(file, known, &after),
    }
}

fn list_text_files(claude_dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(claude_dir).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(".md") || name == "keybindings.json")
        .collect()
}

fn share_text_files(main_dir: &Path, dir: &Path, taken: &mut Taken) -> io::Result<()> {
    let mut names = list_text_files(main_dir);
    names.extend(list_text_files(dir));
    names.sort();
    names.dedup();
    for name in names {
        let (from, to) = (main_dir.join(&name), dir.join(&name));
        let read_digest = |path: &Path| fs::read(path).ok().map(|bytes| digest(&bytes));
        let sides = (read_digest(&from), read_digest(&to));
        match decide(taken, format!("file\n{name}"), sides.0, sides.1) {
            Move::Nothing => {}
            Move::Take => {
                fs::copy(&from, &to)?;
            }
            Move::Remove => fs::remove_file(&to)?,
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link_folder(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn link_folder(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let line = format!(
        "/d /c mklink /J \"{}\" \"{}\"",
        to.display(),
        from.display()
    );
    let output = std::process::Command::new("cmd")
        .raw_arg(line)
        .creation_flags(0x0800_0000)
        .output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(io::Error::other(format!("no link at {}", to.display()))),
    }
}

fn share_folder(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    if fs::symlink_metadata(to).is_err() {
        return link_folder(from, to);
    }
    if from.canonicalize()? == to.canonicalize()? {
        return Ok(());
    }
    for entry in fs::read_dir(from)?.flatten() {
        let (inner, target) = (entry.path(), to.join(entry.file_name()));
        if fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        match inner.is_dir() {
            true => link_folder(&inner, &target)?,
            false => fs::copy(&inner, &target).map(|_| ())?,
        }
    }
    Ok(())
}

fn find_claude_json(claude_dir: &Path) -> PathBuf {
    let inside = claude_dir.join(".claude.json");
    let beside = claude_dir.with_file_name(".claude.json");
    let is_usual = claude_dir.file_name().is_some_and(|name| name == ".claude");
    match is_usual && !inside.is_file() {
        true => beside,
        false => inside,
    }
}

fn load_taken(file: &Path) -> Taken {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn share_setup(main_dir: &Path, dir: &Path) -> Result<(), String> {
    let launcher_dir = dir.join("launcher");
    fs::create_dir_all(&launcher_dir).map_err(|error| error.to_string())?;
    let file = launcher_dir.join("shared-setup.json");
    let mut taken = load_taken(&file);
    let known = taken.clone();
    share_json(
        (&find_settings_file(main_dir), &find_settings_file(dir)),
        "settings",
        is_shared_setting,
        &mut taken,
    )?;
    share_json(
        (&find_claude_json(main_dir), &dir.join(".claude.json")),
        "claude",
        is_shared_in_claude_json,
        &mut taken,
    )?;
    share_text_files(main_dir, dir, &mut taken).map_err(|error| error.to_string())?;
    for folder in [
        "rules",
        "skills",
        "agents",
        "commands",
        "output-styles",
        "themes",
    ] {
        share_folder(&main_dir.join(folder), &dir.join(folder))
            .map_err(|error| format!("could not share {folder}, {error}"))?;
    }
    if taken == known {
        return Ok(());
    }
    let text = serde_json::to_string(&taken).map_err(|error| error.to_string())?;
    fs::write(&file, text).map_err(|error| error.to_string())
}

fn find_shared_main(dir: &Path) -> Option<PathBuf> {
    let first = find_first_dir()?;
    let profiles = Profiles::load(&first.join("launcher"));
    (first != dir && profiles.shares_setup(dir) == Some(true)).then_some(first)
}

pub fn refresh_shared_setup(dir: &Path) {
    let Some(main_dir) = find_shared_main(dir) else {
        return;
    };
    let result = match share_setup(&main_dir, dir) {
        Ok(()) => "ok".to_string(),
        Err(problem) => problem,
    };
    log_event(&dir.join("launcher"), &format!("shared_setup {result}"));
}

pub fn find_plugins_env(dir: &Path) -> Option<PathBuf> {
    let plugins = find_shared_main(dir)?.join("plugins");
    plugins.is_dir().then_some(plugins)
}
