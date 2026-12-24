use std::path::Path;

use super::setup_rows::{Direction, SetupModel};
use super::{SettingsState, SettingsStep, save_after_change};
use crate::chats::retention::{KeepSource, find_longer_keep, raise_keep_days, read_keep_limit};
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

pub(super) fn flip_usage_limits(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.usage_limits = !settings.usage_limits;
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}

pub(super) fn flip_new_view(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
) -> SettingsStep {
    if settings.new_view && state.open_chats > 0 {
        return SettingsStep::LeaveNewView;
    }
    settings.new_view = !settings.new_view;
    model.has_new_view = settings.new_view;
    save_after_change(state, settings, &model.env.launcher_dir);
    SettingsStep::Redraw
}

pub(super) fn flip_chat_alerts(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.chat_alerts = !settings.chat_alerts;
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}

pub(super) fn flip_companion(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.companion = !settings.companion;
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

pub fn lengthen_keep_limit(
    state: &mut SettingsState,
    claude_dir: &Path,
    direction: Direction,
) -> SettingsStep {
    let limit = read_keep_limit(claude_dir);
    if limit.source == KeepSource::Company {
        state.message = Some("your company's Claude settings decide this".to_string());
        return SettingsStep::Redraw;
    }
    let longer = find_longer_keep(limit.days).filter(|_| direction == Direction::Forward);
    let Some(days) = longer else {
        state.message = Some(
            "to keep chats for less time, change cleanupPeriodDays in Claude's settings.json"
                .to_string(),
        );
        return SettingsStep::Redraw;
    };
    state.message = raise_keep_days(claude_dir, days).err();
    SettingsStep::Redraw
}
