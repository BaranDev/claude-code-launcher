use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::app::find_home_dir;
use crate::chats::index::IndexProgress;
use crate::chats::ready::load_ready_chats;
use crate::chats::{Chat, format_size};
use crate::features::tools::{guess_folder, is_any_chat_open};
use crate::pack::{
    Change, PackSource, PackWhat, apply_unpack, build_checklist, is_network_path, plan_pack,
    plan_unpack, read_manifest, write_pack,
};
use crate::profiles::has_own_config_dir;
use crate::transcript::reader::Role;
use crate::transcript::search::{build_search_json, search_chats};

fn load_chats(launcher_dir: &Path) -> Vec<Chat> {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    load_ready_chats(
        claude_dir,
        launcher_dir,
        &launcher_dir.join("cache"),
        &IndexProgress::default(),
    )
}

fn find_source(launcher_dir: &Path) -> Result<PackSource, String> {
    let home = find_home_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let has_config_dir = has_own_config_dir();
    Ok(PackSource::find(
        claude_dir,
        launcher_dir,
        &home,
        has_config_dir,
    ))
}

pub fn search_from_command_line(
    launcher_dir: &Path,
    words: &[String],
    is_json: bool,
) -> Result<String, String> {
    let chats = load_chats(launcher_dir);
    let found = search_chats(&chats, words, 3, &AtomicBool::new(false));
    if is_json {
        return Ok(build_search_json(&chats, &found));
    }
    if found.is_empty() {
        return Err(format!("nothing found for {}", words.join(" ")));
    }
    let lines: Vec<String> = found
        .iter()
        .filter_map(|item| {
            let chat = chats.get(item.chat_index)?;
            let who = match (item.is_changed_file, item.role) {
                (true, _) => "changed",
                (false, Role::You) => "you",
                (false, Role::Claude) => "claude",
            };
            Some(format!(
                "{}  {who}  {}\n  claude --resume {}",
                chat.title, item.snippet, chat.id
            ))
        })
        .collect();
    Ok(lines.join("\n"))
}

pub fn pack_from_command_line(
    launcher_dir: &Path,
    is_everything: bool,
    file: &str,
) -> Result<String, String> {
    let source = find_source(launcher_dir)?;
    let chats = load_chats(launcher_dir);
    let what = match is_everything {
        true => PackWhat::Everything,
        false => PackWhat::Setup,
    };
    let plan = plan_pack(&source, &chats, &what);
    let bytes = write_pack(&source, &plan, Path::new(file))?;
    let mut lines = vec![format!(
        "Saved {} with {} chats to {file}",
        format_size(bytes),
        plan.chat_count
    )];
    lines.extend(plan.blanked.iter().map(|key| format!("Left out {key}")));
    let links = plan.skipped_links.iter();
    lines.extend(links.map(|name| format!("Left out {name}, it is a link to another place")));
    Ok(lines.join("\n"))
}

pub fn unpack_from_command_line(
    launcher_dir: &Path,
    file: &str,
    is_trusted: bool,
) -> Result<String, String> {
    if is_any_chat_open() {
        return Err("close your open chats first, then try again".to_string());
    }
    let source = find_source(launcher_dir)?;
    let pack = PathBuf::from(file);
    let manifest = read_manifest(&pack)?;
    let home = source.home.to_string_lossy().into_owned();
    let folders: Vec<(String, String)> = std::iter::once((manifest.source_home.clone(), home))
        .chain(manifest.project_folders.iter().map(|folder| {
            let guess = guess_folder(folder, &manifest.source_home, &source.home);
            (folder.clone(), guess)
        }))
        .filter(|(_, guess)| !is_network_path(guess))
        .collect();
    let plan = plan_unpack(&pack, &source, &folders)?;
    let taken: BTreeSet<String> = plan
        .items
        .iter()
        .filter(|item| is_trusted && item.runs_programs && item.change == Change::Added)
        .map(|item| item.name.clone())
        .collect();
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let report = apply_unpack(&pack, &source, &plan, &taken, &folders, now_ms)?;
    let mut lines = vec![format!(
        "{} added, {} merged, {} kept as they were",
        report.added.len(),
        report.merged.len(),
        report.kept.len()
    )];
    lines.extend(build_checklist(&manifest, &report));
    let has_left_out = !report.left_out_programs.is_empty();
    lines.extend(has_left_out.then(|| {
        "If you made this file yourself, add --trust before its name to take what was left out"
            .to_string()
    }));
    Ok(lines.join("\n"))
}
