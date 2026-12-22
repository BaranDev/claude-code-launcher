use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::{ToolScene, ToolsEnd};
use super::pack_screen::find_pack_source;
use super::text_input::{ask_text, draw_wait, show_message};
use crate::features::chat_tabs::sessions::list_sessions;
use crate::pack::{
    Change, Manifest, PackSource, UnpackItem, UnpackPlan, apply_unpack, build_checklist,
    plan_unpack, read_manifest,
};

const TITLE: &str = "UNPACK";

fn is_any_chat_open() -> bool {
    list_sessions(&std::env::var_os("PATH").unwrap_or_default())
        .is_some_and(|sessions| sessions.iter().any(|session| session.process_id.is_some()))
}

fn clean_path(typed: &str) -> PathBuf {
    PathBuf::from(typed.trim().trim_matches(['"', '\'']))
}

pub fn guess_folder(folder: &str, source_home: &str, home: &Path) -> String {
    let normal = |path: &str| path.replace('\\', "/");
    let (folder_text, home_text) = (normal(folder), normal(source_home));
    let Some(rest) = folder_text.strip_prefix(home_text.trim_end_matches('/')) else {
        return folder.to_string();
    };
    rest.split('/')
        .filter(|part| !part.is_empty())
        .fold(home.to_path_buf(), |path, part| path.join(part))
        .to_string_lossy()
        .into_owned()
}

fn ask_folders(
    stage: &mut Stage,
    manifest: &Manifest,
    home: &Path,
) -> Option<Vec<(String, String)>> {
    let mut pairs = vec![(
        manifest.source_home.clone(),
        home.to_string_lossy().into_owned(),
    )];
    for folder in &manifest.project_folders {
        let guess = guess_folder(folder, &manifest.source_home, home);
        if Path::new(&guess).is_dir() {
            pairs.push((folder.clone(), guess));
            continue;
        }
        let lines = [
            format!("Chats in this file belong to {folder}."),
            "Where is that project on this computer? Keep the suggestion if you will copy it there later.".to_string(),
        ];
        pairs.push((folder.clone(), ask_text(stage, TITLE, &lines, &guess)?));
    }
    Some(pairs)
}

pub fn describe_item(item: &UnpackItem, is_taken: bool) -> ListEntry {
    let note = match (item.runs_programs, item.change, is_taken) {
        (true, _, false) => "runs programs, left out",
        (true, _, true) => "runs programs, taken",
        (_, Change::Added, _) => "new",
        (_, Change::Same, _) => "same",
        (_, Change::Changed, true) => "take the one in the file",
        (_, Change::Changed, false) => "different, keep mine",
    };
    ListEntry::new(item.name.clone(), note)
}

fn choose_items(stage: &mut Stage, plan: &UnpackPlan) -> Option<BTreeSet<String>> {
    let count = |wanted: Change| {
        plan.items
            .iter()
            .filter(|item| item.change == wanted && !item.runs_programs)
            .count()
    };
    let asked: Vec<&UnpackItem> = plan
        .items
        .iter()
        .filter(|item| item.runs_programs || item.change == Change::Changed)
        .collect();
    let mut taken = BTreeSet::new();
    let mut selected = 0;
    loop {
        let mut entries = vec![ListEntry::new("Unpack now", "")];
        if !asked.is_empty() {
            entries.push(ListEntry::heading("Enter changes a choice"));
        }
        entries.extend(
            asked
                .iter()
                .map(|item| describe_item(item, taken.contains(&item.name))),
        );
        let screen = ListScreen {
            title: TITLE,
            intro: vec![
                format!(
                    "{} new, {} different, {} the same. A copy of everything that gets replaced is kept.",
                    count(Change::Added),
                    count(Change::Changed),
                    count(Change::Same)
                ),
                "Hooks and MCP servers run programs. Take them only from a file you trust."
                    .to_string(),
            ],
            entries,
            enter_label: "choose",
            keys: Vec::new(),
        };
        let ListEnd::Picked(index) = run_list(stage, &screen, selected) else {
            return None;
        };
        selected = index;
        let Some(item) = index.checked_sub(2).and_then(|index| asked.get(index)) else {
            return Some(taken);
        };
        if !taken.remove(&item.name) {
            taken.insert(item.name.clone());
        }
    }
}

fn unpack(
    stage: &mut Stage,
    source: &PackSource,
    pack: &Path,
) -> Result<Option<Vec<String>>, String> {
    let manifest = read_manifest(pack)?;
    let Some(folders) = ask_folders(stage, &manifest, &source.home) else {
        return Ok(None);
    };
    draw_wait(stage, TITLE, "Comparing with this computer...".to_string());
    let plan = plan_unpack(pack, source, &folders)?;
    let Some(taken) = choose_items(stage, &plan) else {
        return Ok(None);
    };
    draw_wait(stage, TITLE, "Unpacking...".to_string());
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let report = apply_unpack(pack, source, &plan, &taken, &folders, now_ms)?;
    let mut lines = vec![format!(
        "Done. {} added, {} replaced, {} merged, {} kept as they were.",
        report.added.len(),
        report.replaced.len(),
        report.merged.len(),
        report.kept.len()
    )];
    if let Some(backup) = &report.backup_dir {
        lines.push(format!("Old files are in {}", backup.display()));
    }
    lines.push("What is left to do".to_string());
    lines.extend(
        build_checklist(&manifest, &report)
            .into_iter()
            .map(|step| format!("- {step}")),
    );
    Ok(Some(lines))
}

pub fn unpack_file(stage: &mut Stage, scene: &ToolScene) -> ToolsEnd {
    if is_any_chat_open() {
        return ToolsEnd::Problem("close your open chats first, then unpack".to_string());
    }
    let question = ["Where is the file? Type or paste its path.".to_string()];
    let Some(typed) = ask_text(stage, TITLE, &question, "") else {
        return ToolsEnd::Closed;
    };
    let source = match find_pack_source(scene) {
        Ok(source) => source,
        Err(problem) => return ToolsEnd::Problem(problem),
    };
    match unpack(stage, &source, &clean_path(&typed)) {
        Ok(None) => ToolsEnd::Closed,
        Ok(Some(lines)) => {
            show_message(stage, TITLE, lines);
            ToolsEnd::Reload("Unpacked.".to_string())
        }
        Err(problem) => ToolsEnd::Problem(problem),
    }
}
