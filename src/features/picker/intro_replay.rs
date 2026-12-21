use std::path::Path;
use std::sync::mpsc;

use super::{Action, Picker};
use crate::chats::Chat;
use crate::chats::index::IndexProgress;
use crate::features::intro::play_intro;
use crate::skin::Skin;
use crate::term::session::Session;

impl Picker {
    pub(super) fn request_intro_replay(&self) -> Action {
        match self.is_folder_view || self.is_selecting() {
            true => Action::None,
            false => Action::ReplayIntro,
        }
    }
}

pub(super) fn replay_intro(
    session: &mut Session,
    skin: &Skin,
    name: &str,
    launcher_dir: &Path,
    chats: &[Chat],
) {
    let (sender, receiver) = mpsc::channel();
    let _ = sender.send(chats.to_vec());
    let progress = IndexProgress::default();
    play_intro(
        session,
        skin,
        &receiver,
        name,
        &launcher_dir.join("cache"),
        &progress,
    );
}
