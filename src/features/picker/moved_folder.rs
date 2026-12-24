use std::path::Path;

use super::paths::resolve_folder;
use super::{Outcome, Picker};
use crate::chats::Chat;
use crate::chats::moved::remember_moved_folder;
use crate::log::{log_event, shorten_id};
use crate::text::has_tab_or_line_break;

impl Picker {
    pub(super) fn open_in_new_folder(&self, chat: &Chat, typed: &str) -> Result<Outcome, String> {
        let folder = resolve_folder(typed, &self.home)
            .ok_or_else(|| format!("There is no folder at {typed}."))?;
        let dir = folder.to_string_lossy().into_owned();
        if has_tab_or_line_break(&dir) {
            return Err("This folder name has a tab or a line break in it.".to_string());
        }
        self.remember_folder(&chat.dir, &dir);
        log_event(
            &self.launcher_dir,
            &format!("resume_moved id={}", shorten_id(&chat.id)),
        );
        Ok(Outcome::Resume {
            dir,
            id: chat.id.clone(),
        })
    }

    fn remember_folder(&self, old: &str, new: &str) {
        if self.launcher_dir == Path::new("") {
            return;
        }
        let _ = remember_moved_folder(&self.launcher_dir, old, new);
    }
}
