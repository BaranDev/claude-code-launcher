use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::ToolsEnd;
use crate::clipboard::copy_text;
use crate::open_url::{open_in_text_editor, show_in_folder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedStep {
    Open,
    Copy,
    ShowFolder,
    Leave,
}

const STEPS: [SavedStep; 4] = [
    SavedStep::Open,
    SavedStep::Copy,
    SavedStep::ShowFolder,
    SavedStep::Leave,
];

pub fn build_saved_menu(file: &Path) -> ListScreen<'static> {
    ListScreen {
        title: "CHAT SAVED",
        intro: vec![
            "The whole chat is in this file now.".to_string(),
            file.display().to_string(),
        ],
        entries: vec![
            ListEntry::new("Open it", "in your usual app for this kind of file"),
            ListEntry::new("Copy the whole chat", "to paste it somewhere"),
            ListEntry::new("Show it in its folder", ""),
            ListEntry::new("Back to Home", ""),
        ],
        enter_label: "choose",
        keys: Vec::new(),
    }
}

pub fn describe_place(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let folder = file.parent().and_then(Path::file_name).unwrap_or_default();
    format!("{name} in {}", folder.to_string_lossy())
}

pub fn describe_saved_step(step: SavedStep, file: &Path, result: Result<(), String>) -> ToolsEnd {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let place = describe_place(file);
    match (step, result) {
        (_, Err(problem)) => ToolsEnd::Problem(format!("{problem}. The chat is saved as {place}")),
        (SavedStep::Open, Ok(())) => ToolsEnd::Notice(format!("Opening {name}")),
        (SavedStep::Copy, Ok(())) => {
            ToolsEnd::Notice("The whole chat is copied, paste it anywhere".to_string())
        }
        (SavedStep::ShowFolder, Ok(())) => {
            ToolsEnd::Notice(format!("Opening the folder with {name}"))
        }
        (SavedStep::Leave, Ok(())) => ToolsEnd::Notice(format!("Saved as {place}")),
    }
}

pub fn ask_after_save(stage: &mut Stage, file: &Path, text: &str) -> ToolsEnd {
    let step = match run_list(stage, &build_saved_menu(file), 0) {
        ListEnd::Picked(index) => STEPS.get(index).copied().unwrap_or(SavedStep::Leave),
        ListEnd::Key(..) | ListEnd::Closed => SavedStep::Leave,
    };
    let result = match step {
        SavedStep::Open => open_in_text_editor(file),
        SavedStep::Copy => copy_text(text),
        SavedStep::ShowFolder => show_in_folder(file),
        SavedStep::Leave => Ok(()),
    };
    describe_saved_step(step, file, result)
}
