use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::{ToolScene, ToolsEnd};
use super::text_input::draw_wait;
use crate::chats::{Chat, find_leaf, format_age_phrase};
use crate::undo::{
    ChangeKind, FileChange, Snapshot, UNDO_LABEL, UndoSettings, is_git_installed, list_snapshots,
    preview_restore, restore,
};

const TITLE: &str = "UNDO FILE CHANGES";

pub fn count_files(count: usize) -> String {
    match count {
        1 => "1 file".to_string(),
        count => format!("{count} files"),
    }
}

fn describe_failure(problem: String) -> ToolsEnd {
    ToolsEnd::Problem(problem)
}

fn offer_undo(
    stage: &mut Stage,
    launcher_dir: &Path,
    folder: &Path,
    settings: &mut UndoSettings,
) -> ToolsEnd {
    let screen = ListScreen {
        title: TITLE,
        intro: vec![
            "The launcher can save your project before each message you send, so you can go back when a change goes wrong.".to_string(),
            "Copies stay on this computer for 14 days. Your own git history is never touched.".to_string(),
            "Not covered are files your .gitignore skips, files over 50 MB, folders with their own git, databases and websites.".to_string(),
        ],
        entries: vec![
            ListEntry::new("Turn on", format!("for {}", find_leaf(&folder.to_string_lossy()))),
            ListEntry::new("Turn on", "for every folder"),
            ListEntry::new("Not now", ""),
        ],
        enter_label: "choose",
        keys: Vec::new(),
    };
    let scope = match run_list(stage, &screen, 0) {
        ListEnd::Picked(0) => {
            settings.turn_on(folder);
            "this folder"
        }
        ListEnd::Picked(1) => {
            settings.all_folders = true;
            settings.turn_on(folder);
            "every folder"
        }
        _ => return ToolsEnd::Closed,
    };
    match settings.save(launcher_dir) {
        Ok(()) => ToolsEnd::Notice(format!(
            "Undo is on for {scope}. The first copy is saved when you send a message."
        )),
        Err(problem) => describe_failure(problem),
    }
}

fn describe_snapshot(snapshot: &Snapshot, newer: Option<&Snapshot>, now_ms: i64) -> ListEntry {
    let age = format_age_phrase(now_ms, snapshot.at_ms);
    if snapshot.is_dropped {
        return ListEntry::new(
            snapshot.label.clone(),
            format!("no copy, it took too long  {age}"),
        );
    }
    let changed = newer.map_or_else(
        || age.clone(),
        |newer| format!("{} changed after  {age}", count_files(newer.changed_files)),
    );
    ListEntry::new(crate::text::clip(&snapshot.label, 34), changed)
}

pub fn list_snapshot_entries(snapshots: &[Snapshot], now_ms: i64) -> Vec<ListEntry> {
    snapshots
        .iter()
        .enumerate()
        .map(|(index, snapshot)| {
            let newer = index.checked_sub(1).and_then(|newer| snapshots.get(newer));
            describe_snapshot(snapshot, newer, now_ms)
        })
        .collect()
}

fn describe_change(change: &FileChange) -> ListEntry {
    let word = match change.kind {
        ChangeKind::Added => "comes back",
        ChangeKind::Changed => "goes back",
        ChangeKind::Deleted => "is removed",
    };
    ListEntry::new(change.path.clone(), word)
}

pub fn ask_to_go_back(label: &str) -> String {
    match label == UNDO_LABEL {
        true => format!("Go back to before {label}?"),
        false => format!("Go back to before \"{label}\"?"),
    }
}

fn confirm_restore(stage: &mut Stage, snapshot: &Snapshot, changes: &[FileChange]) -> bool {
    let shown = changes.iter().take(200).map(describe_change);
    let screen = ListScreen {
        title: TITLE,
        intro: vec![
            ask_to_go_back(&snapshot.label),
            format!(
                "{} will change. The files you have now are saved first, so you can undo this too.",
                count_files(changes.len())
            ),
        ],
        entries: std::iter::once(ListEntry::new("Go back", ""))
            .chain([ListEntry::heading("Files")])
            .chain(shown)
            .collect(),
        enter_label: "go back",
        keys: Vec::new(),
    };
    run_list(stage, &screen, 0) == ListEnd::Picked(0)
}

fn restore_snapshot(
    stage: &mut Stage,
    launcher_dir: &Path,
    folder: &Path,
    snapshot: &Snapshot,
) -> ToolsEnd {
    draw_wait(stage, TITLE, "Comparing files...".to_string());
    let changes = match preview_restore(launcher_dir, folder, &snapshot.id) {
        Ok(changes) => changes,
        Err(problem) => return describe_failure(problem),
    };
    if changes.is_empty() {
        return ToolsEnd::Notice("Nothing to undo, your files are already like that.".to_string());
    }
    if !confirm_restore(stage, snapshot, &changes) {
        return ToolsEnd::Closed;
    }
    draw_wait(stage, TITLE, "Putting your files back...".to_string());
    match restore(launcher_dir, folder, &snapshot.id) {
        Ok(_) => ToolsEnd::Notice(format!(
            "{} went back. Undo again to get your changes back.",
            count_files(changes.len())
        )),
        Err(problem) => describe_failure(problem),
    }
}

fn pick_snapshot(
    stage: &mut Stage,
    launcher_dir: &Path,
    folder: &Path,
    settings: &mut UndoSettings,
) -> ToolsEnd {
    let snapshots = list_snapshots(launcher_dir, folder);
    let intro = match snapshots.is_empty() {
        true => "Nothing saved yet. The first copy is saved when you send a message.",
        false => "Go back to before",
    };
    let screen = ListScreen {
        title: TITLE,
        intro: vec![intro.to_string()],
        entries: list_snapshot_entries(&snapshots, jiff::Timestamp::now().as_millisecond()),
        enter_label: "see files",
        keys: vec![('o', "turn off")],
    };
    let mut selected = 0;
    loop {
        match run_list(stage, &screen, selected) {
            ListEnd::Closed => return ToolsEnd::Closed,
            ListEnd::Key(..) => {
                settings.turn_off(folder);
                return match settings.save(launcher_dir) {
                    Ok(()) => ToolsEnd::Notice("Undo is off for this folder.".to_string()),
                    Err(problem) => describe_failure(problem),
                };
            }
            ListEnd::Picked(index) if snapshots[index].is_dropped => selected = index,
            ListEnd::Picked(index) => {
                selected = index;
                let end = restore_snapshot(stage, launcher_dir, folder, &snapshots[index]);
                if end != ToolsEnd::Closed {
                    return end;
                }
            }
        }
    }
}

pub fn run_undo(stage: &mut Stage, scene: &ToolScene, chat: &Chat) -> ToolsEnd {
    if !is_git_installed() {
        return ToolsEnd::Problem("undo needs git, and git is not installed".to_string());
    }
    let folder = Path::new(&chat.dir);
    let mut settings = UndoSettings::load(scene.launcher_dir);
    if !settings.is_on_for(folder) {
        return offer_undo(stage, scene.launcher_dir, folder, &mut settings);
    }
    if let Some(name) = scene.tabs.find_busy_chat_in(folder) {
        return ToolsEnd::Problem(format!(
            "{name} is working in this folder, wait until it is done"
        ));
    }
    pick_snapshot(stage, scene.launcher_dir, folder, &mut settings)
}
