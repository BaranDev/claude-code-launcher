use std::path::Path;

use super::paths::resolve_folder;
use super::rename::RenameTarget;
use super::{Action, Outcome, Picker};
use crate::chats::Chat;
use crate::chats::moved::remember_moved_folder;
use crate::log::{log_event, shorten_id};
use crate::text::has_tab_or_line_break;

impl Picker {
    pub(super) fn ask_new_folder(&mut self, index: usize, typed: String, reason: String) -> Action {
        let action = self.begin_rename(RenameTarget::MovedFolder(index), typed);
        self.show_error(reason);
        action
    }

    pub(super) fn open_in_new_folder(
        &mut self,
        index: usize,
        typed: &str,
        chats: &[Chat],
    ) -> Action {
        let Some(chat) = chats.get(index) else {
            return Action::Redraw;
        };
        let Some(folder) = resolve_folder(typed, &self.home) else {
            let reason = format!("no folder at {typed}, type where it is now");
            return self.ask_new_folder(index, typed.to_string(), reason);
        };
        let dir = folder.to_string_lossy().into_owned();
        if has_tab_or_line_break(&dir) {
            return self.reject_unsafe_dir(&dir);
        }
        self.remember_folder(&chat.dir, &dir);
        log_event(
            &self.launcher_dir,
            &format!("resume_moved id={}", shorten_id(&chat.id)),
        );
        Action::Done(Outcome::Resume {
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
