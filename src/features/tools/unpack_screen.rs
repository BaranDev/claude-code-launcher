use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::{ToolScene, ToolsEnd};
use super::pack_screen::find_pack_source;
use super::text_input::{ask_path, draw_wait, show_message};
use crate::app::find_home_dir;
use crate::app::find_launcher_dir;
use crate::features::chat_tabs::sessions::list_sessions;
use crate::features::picker::folders::FolderList;
use crate::features::popups::{Popup, PopupKind};
use crate::pack::{
    Change, Manifest, PackSource, UnpackItem, UnpackPlan, apply_unpack, build_checklist,
    is_network_path, name_item, plan_unpack, read_manifest,
};

const TITLE: &str = "Open a transfer file";

pub fn is_any_chat_open() -> bool {
    find_launcher_dir()
        .and_then(|launcher_dir| list_sessions(launcher_dir.parent()?))
        .is_some_and(|sessions| sessions.iter().any(|session| session.process_id.is_some()))
}

fn clean_path(typed: &str) -> PathBuf {
    PathBuf::from(typed.trim().trim_matches(['"', '\'']))
}

fn is_pack_name(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with("claude-") && name.ends_with(".tar.gz")
}

pub fn find_newest_pack(folders: &[PathBuf]) -> Option<PathBuf> {
    folders
        .iter()
        .filter_map(|folder| folder.read_dir().ok())
        .flat_map(|entries| entries.flatten())
        .map(|entry| entry.path())
        .filter(|file| is_pack_name(file) && file.is_file())
        .max_by_key(|file| file.metadata().and_then(|details| details.modified()).ok())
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
        let guess = match is_network_path(&guess) {
            true => home.to_string_lossy().into_owned(),
            false if Path::new(&guess).is_dir() => {
                pairs.push((folder.clone(), guess));
                continue;
            }
            false => guess,
        };
        let lines = [
            format!("Chats in this file belong to {folder}."),
            "Where is that project on this computer? Keep the suggestion if you will copy it there later.".to_string(),
        ];
        pairs.push((
            folder.clone(),
            ask_path(stage, TITLE, &lines, &guess, FolderList::new())?,
        ));
    }
    Some(pairs)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub names: Vec<String>,
    pub is_new: bool,
}

pub fn group_choices(items: &[UnpackItem]) -> Vec<Choice> {
    let mut choices: Vec<Choice> = Vec::new();
    let asked = items.iter().filter(|item| {
        item.change == Change::Changed || (item.runs_programs && item.change == Change::Added)
    });
    for item in asked {
        let label = name_item(&item.name);
        match choices.iter_mut().find(|choice| choice.label == label) {
            Some(choice) => choice.names.push(item.name.clone()),
            None => choices.push(Choice {
                label,
                names: vec![item.name.clone()],
                is_new: item.change == Change::Added,
            }),
        }
    }
    choices
}

pub fn describe_choice(choice: &Choice, taken: &BTreeSet<String>) -> ListEntry {
    let is_taken = choice.names.iter().all(|name| taken.contains(name));
    let note = match (is_taken, choice.is_new) {
        (true, _) => "bring in",
        (false, true) => "leave out",
        (false, false) => "you have another version, keep mine",
    };
    ListEntry::new(choice.label.clone(), note)
}

fn toggle_choice(choice: &Choice, taken: &mut BTreeSet<String>) {
    let is_taken = choice.names.iter().all(|name| taken.contains(name));
    for name in &choice.names {
        match is_taken {
            true => taken.remove(name),
            false => taken.insert(name.clone()),
        };
    }
}

fn describe_counts(items: &[UnpackItem]) -> String {
    let count = |wanted: Change| items.iter().filter(|item| item.change == wanted).count();
    format!(
        "{} new, {} different, {} the same. A copy of everything that gets replaced is kept.",
        count(Change::Added),
        count(Change::Changed),
        count(Change::Same)
    )
}

fn choose_items(stage: &mut Stage, plan: &UnpackPlan) -> Option<BTreeSet<String>> {
    let choices = group_choices(&plan.items);
    let mut taken = BTreeSet::new();
    let mut selected = 0;
    loop {
        let mut entries = vec![
            ListEntry::new("Bring it in", "with the choices below"),
            ListEntry::new("Bring in everything", "only if you made this file yourself"),
        ];
        if !choices.is_empty() {
            entries.push(ListEntry::heading("Enter changes a choice"));
        }
        entries.extend(choices.iter().map(|choice| describe_choice(choice, &taken)));
        let screen = ListScreen::new(
            TITLE,
            vec![
                describe_counts(&plan.items),
                "Skills, agents, commands, rules, hooks and MCP servers can run programs or tell Claude what to do. Bring them in only from a file you trust.".to_string(),
            ],
            entries,
        );
        let ListEnd::Picked(index) = run_list(stage, &screen, selected) else {
            return None;
        };
        selected = index;
        match index {
            0 => return Some(taken),
            1 => return Some(plan.items.iter().map(|item| item.name.clone()).collect()),
            _ => toggle_choice(&choices[index - 3], &mut taken),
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
    draw_wait(stage, TITLE, "Bringing it in...".to_string());
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let report = apply_unpack(pack, source, &plan, &taken, &folders, now_ms)?;
    let mut lines = vec![format!(
        "Done. {} added, {} replaced, {} combined, {} kept as they were.",
        report.added.len(),
        report.replaced.len(),
        report.merged.len(),
        report.kept.len()
    )];
    if let Some(backup) = &report.backup_dir {
        lines.push(format!(
            "Old files stay in {} for 30 days",
            backup.display()
        ));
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
        return ToolsEnd::Problem("close your open chats first, then try again".to_string());
    }
    let found = find_home_dir().and_then(|home| {
        find_newest_pack(&[home.join("Documents"), home.join("Downloads"), home.clone()])
    });
    let question = match found {
        Some(_) => "Found this file. Press Enter to use it, or type where another one is.",
        None => "Where is the file? Type or paste where it is.",
    };
    let first = found.map_or_else(String::new, |file| file.display().to_string());
    let Some(typed) = ask_path(
        stage,
        TITLE,
        &[question.to_string()],
        &first,
        FolderList::new().with_packs(true),
    ) else {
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
            ToolsEnd::Reload("Done, it is all here.".to_string())
        }
        Err(problem) => {
            let problem = Popup::new(PopupKind::Problem, &problem).text;
            show_message(stage, TITLE, vec![problem]);
            ToolsEnd::Closed
        }
    }
}
