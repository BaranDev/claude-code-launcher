use super::{Action, Outcome, Picker};
use crate::log::log_event;
use crate::text::{has_tab_or_line_break, remove_control_chars};

impl Picker {
    pub(super) fn reject_unsafe_dir(&mut self, dir: &str) -> Action {
        self.show_error(format!(
            "folder name has a tab or line break: {}",
            remove_control_chars(dir)
        ));
        Action::Redraw
    }

    pub(super) fn start_chat_in(&mut self, dir: String) -> Action {
        if has_tab_or_line_break(&dir) {
            return self.reject_unsafe_dir(&dir);
        }
        log_event(&self.launcher_dir, "new_chat");
        Action::Done(Outcome::NewChat { dir })
    }
}
