use std::path::Path;

use super::{SettingsState, SettingsStep, save_after_change};
use crate::settings::Settings;

pub(super) fn flip_update_check(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.update_check = !settings.update_check;
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}

pub(super) fn flip_chat_skin(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.chat_skin = !settings.chat_skin;
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}
