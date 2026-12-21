use std::path::Path;

use super::setup_rows::Direction;
use super::{SettingsState, SettingsStep, save_after_change};
use crate::settings::{PAGE_SIZES, Settings};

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

pub fn step_page_size(current: usize, direction: Direction) -> usize {
    let count = PAGE_SIZES.len();
    let index = PAGE_SIZES
        .iter()
        .position(|size| *size == current)
        .unwrap_or(0);
    let next = match direction {
        Direction::Forward => (index + 1) % count,
        Direction::Backward => (index + count - 1) % count,
    };
    PAGE_SIZES[next]
}

pub(super) fn cycle_page_size(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
    direction: Direction,
) -> SettingsStep {
    settings.page_size = step_page_size(settings.page_size, direction);
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}
