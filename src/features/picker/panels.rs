use std::path::Path;

use super::{Action, Picker};
use crate::features::panel::StatusContext;
use crate::features::settings_panel::run_settings;
use crate::features::status::{StatusExit, run_status};
use crate::settings::{Settings, describe_save_failure};
use crate::skin::Skin;
use crate::term::session::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Panel {
    Status,
    Settings,
}

pub(super) fn find_first_panel(action: &Action) -> Panel {
    match action {
        Action::OpenSettings => Panel::Settings,
        _ => Panel::Status,
    }
}

pub(super) fn run_panels(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    context: &StatusContext,
    settings: &mut Settings,
    first: Panel,
) -> Option<String> {
    if first == Panel::Status {
        let exit = run_status(session, backdrop, skin, context.launcher_dir);
        if exit == StatusExit::Closed {
            return None;
        }
    }
    run_settings(session, backdrop, skin, context, settings).skin_changed
}

pub(super) fn save_animations_change(
    picker: &mut Picker,
    settings: &mut Settings,
    launcher_dir: &Path,
) {
    if picker.has_animations == settings.animations {
        return;
    }
    settings.animations = picker.has_animations;
    picker.message = settings
        .save(launcher_dir)
        .err()
        .map(|error| describe_save_failure(launcher_dir, &error));
}
