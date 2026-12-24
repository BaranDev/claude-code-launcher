use std::path::Path;
use std::time::Duration;

use super::settings::UndoSettings;
use super::snapshot::{clip_label, take_snapshot};
use crate::log::log_event;

pub fn run_undo_hook(
    launcher_dir: &Path,
    event: &str,
    folder: &str,
    chat_id: &str,
    prompt: Option<&str>,
) {
    let Some(label) = build_hook_label(event, prompt) else {
        return;
    };
    let folder = Path::new(folder);
    if !UndoSettings::load(launcher_dir).is_on_for(folder) {
        return;
    }
    let taken = take_snapshot(
        launcher_dir,
        folder,
        chat_id,
        &label,
        Duration::from_secs(2),
    );
    if let Err(reason) = taken {
        log_event(launcher_dir, &format!("undo snapshot skipped, {reason}"));
    }
}

fn build_hook_label(event: &str, prompt: Option<&str>) -> Option<String> {
    match event {
        "SessionStart" => Some("Chat started".to_string()),
        "UserPromptSubmit" => Some(clip_label(prompt.unwrap_or_default())),
        _ => None,
    }
}
