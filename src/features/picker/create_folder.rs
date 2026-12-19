use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};

use crate::text::has_tab_or_line_break;

use super::paths::{FolderTarget, find_folder_target};
use super::{Action, Outcome, Picker, is_control_shortcut};

pub fn create_folder(path: &Path) -> io::Result<()> {
    if path.exists() && !path.is_dir() {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "a file is in the way",
        ));
    }
    fs::create_dir_all(path)
}

impl Picker {
    pub fn is_confirming_create(&self) -> bool {
        self.create_target.is_some()
    }

    pub(super) fn offer_create_or_reject(&mut self, typed: &str, home: &Path) -> Action {
        let Some(FolderTarget::Missing(path)) = find_folder_target(typed, home) else {
            self.show_error(format!("no chat or folder matches \"{typed}\""));
            return Action::Redraw;
        };
        let unsafe_name = path.to_string_lossy().into_owned();
        if has_tab_or_line_break(&unsafe_name) {
            return self.reject_unsafe_dir(&unsafe_name);
        }
        self.last_click = None;
        self.show_error(format!("create {} and start a chat there?", path.display()));
        self.create_target = Some(path);
        Action::Redraw
    }

    pub(super) fn handle_create_key(&mut self, key: KeyEvent) -> Action {
        if is_control_shortcut(&key) && key.code == KeyCode::Char('c') {
            return Action::Done(Outcome::Leave);
        }
        if is_control_shortcut(&key) && key.code == KeyCode::Char('q') {
            return Action::Done(Outcome::Quit);
        }
        match key.code {
            KeyCode::Enter => self.create_and_start_chat(),
            _ => self.cancel_create(),
        }
    }

    pub(super) fn cancel_create(&mut self) -> Action {
        self.create_target = None;
        self.message = None;
        Action::Redraw
    }

    fn create_and_start_chat(&mut self) -> Action {
        let Some(path) = self.create_target.take() else {
            return Action::None;
        };
        match create_folder(&path) {
            Ok(()) => self.start_chat_in(path.to_string_lossy().into_owned()),
            Err(error) => {
                self.show_error(format!("could not create the folder: {error}"));
                Action::Redraw
            }
        }
    }
}
