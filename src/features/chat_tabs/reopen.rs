use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::background::has_empty_box;
use super::close_box::show_progress;
use super::host::TabHost;
use super::sessions::list_sessions;
use super::tab::{ChatTab, TabKind};
use crate::chats::Chat;
use crate::features::picker::Outcome;
use crate::profiles::find_chosen_dir;
use crate::term::session::Session;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedChat {
    pub folder: String,
    pub chat_id: Option<String>,
    pub background_id: Option<String>,
    pub is_side_by_side: bool,
}

fn find_saved_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("reopen.json")
}

pub fn is_restarting(launcher_dir: &Path) -> bool {
    fs::metadata(find_saved_file(launcher_dir))
        .and_then(|meta| meta.modified())
        .is_ok_and(|time| {
            time.elapsed()
                .is_ok_and(|age| age < Duration::from_secs(120))
        })
}

pub fn take_saved_chats(launcher_dir: &Path) -> Vec<SavedChat> {
    let is_fresh = is_restarting(launcher_dir);
    let path = find_saved_file(launcher_dir);
    let bytes = fs::read(&path).unwrap_or_default();
    let _ = fs::remove_file(path);
    match is_fresh {
        true => serde_json::from_slice(&bytes).unwrap_or_default(),
        false => Vec::new(),
    }
}

pub fn save_chats(launcher_dir: &Path, chats: &[SavedChat]) -> Result<(), String> {
    let text = serde_json::to_string(chats).map_err(|error| error.to_string())?;
    let path = find_saved_file(launcher_dir);
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

impl SavedChat {
    pub fn to_outcome(&self) -> Outcome {
        let dir = self.folder.clone();
        match (self.chat_id.clone(), self.background_id.clone()) {
            (Some(id), Some(background_id)) => Outcome::Attach {
                dir,
                id,
                background_id,
            },
            (Some(id), None) => Outcome::Resume { dir, id },
            (None, _) => Outcome::NewChat { dir },
        }
    }
}

impl TabHost {
    fn list_open(&self) -> impl Iterator<Item = &ChatTab> {
        self.tabs.iter().filter(|tab| tab.exit.is_none())
    }

    pub fn can_restart(&self) -> bool {
        find_chosen_dir().is_none()
            && self
                .list_open()
                .filter(|tab| tab.start.kind == TabKind::Own)
                .all(|tab| tab.live().is_at_rest())
    }

    fn describe_open_tab(&self, tab: &ChatTab) -> Result<SavedChat, String> {
        let is_empty = tab.has_nothing_to_keep();
        let chat_id = tab.start.chat_id.clone().filter(|_| !is_empty);
        if chat_id.is_none() && !is_empty {
            return Err(format!(
                "No restart yet, Claude did not say which chat {} is.",
                tab.find_name()
            ));
        }
        if tab.start.kind == TabKind::Own && !has_empty_box(tab) {
            return Err(format!(
                "No restart yet, {} has a message you did not send.",
                tab.find_name()
            ));
        }
        Ok(SavedChat {
            folder: tab.start.folder.clone(),
            chat_id,
            background_id: tab.start.background_id.clone(),
            is_side_by_side: self.merged.contains(&tab.id),
        })
    }

    pub fn close_for_restart(&mut self, session: &mut Session) -> Result<(), String> {
        let line = "Getting your chats ready...".to_string();
        show_progress(session, &self.colors, &self.painter, line);
        let sessions = list_sessions(&std::env::var_os("PATH").unwrap_or_default());
        self.lookup.remember(sessions);
        self.learn_from_sessions();
        let saved: Vec<SavedChat> = self
            .list_open()
            .map(|tab| self.describe_open_tab(tab))
            .collect::<Result<_, _>>()?;
        if !self.can_restart() {
            return Err("No restart yet, a chat started working again.".to_string());
        }
        save_chats(&self.launcher_dir, &saved)?;
        self.tabs.clear();
        self.merged.clear();
        self.selected = None;
        Ok(())
    }

    pub fn reopen_saved_chats(&mut self, chats: &[Chat]) {
        let saved = std::mem::take(&mut self.saved);
        if !self.is_on {
            return;
        }
        for chat in &saved {
            if let Err(problem) = self.open_chat(&chat.to_outcome(), chats) {
                self.notice = Some(format!("A chat did not open again, {problem}."));
                continue;
            }
            self.merged
                .extend(self.selected.filter(|_| chat.is_side_by_side));
        }
    }
}

#[cfg(test)]
#[path = "reopen_tests.rs"]
mod tests;
