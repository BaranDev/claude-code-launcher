use std::path::Path;

use super::Outcome;
use super::{Action, Picker};
use crate::features::panel::StatusContext;
use crate::features::settings_panel::{SettingsResult, run_settings};
use crate::features::status::{StatusExit, run_status};
use crate::features::whats_new::show_current_whats_new;
use crate::log::log_event;
use crate::settings::{Settings, describe_save_failure};
use crate::skin::Skin;
use crate::term::Painter;
use crate::term::session::Session;
use crate::updates::offer::UpdateSession;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Panel {
    Status,
    Settings,
}

impl Panel {
    pub(super) fn from_action(action: &Action) -> Option<Panel> {
        match action {
            Action::OpenStatus => Some(Panel::Status),
            Action::OpenSettings => Some(Panel::Settings),
            Action::None
            | Action::Redraw
            | Action::Done(_)
            | Action::OpenDeleted
            | Action::OpenTools
            | Action::ReplayIntro => None,
        }
    }
}

fn run_status_first(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    launcher_dir: &Path,
    first: Panel,
) -> StatusExit {
    match first {
        Panel::Status => run_status(session, backdrop, skin, launcher_dir),
        Panel::Settings => StatusExit::OpenSettings,
    }
}

fn show_whats_new(session: &mut Session, skin: &Skin) -> Option<Outcome> {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    show_current_whats_new(session, &skin.colors, &painter);
    None
}

pub(super) fn run_panels(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    context: &StatusContext,
    settings: &mut Settings,
    updates: &mut UpdateSession,
    first: Panel,
) -> Option<Outcome> {
    let exit = run_status_first(session, backdrop, skin, context.launcher_dir, first);
    match exit {
        StatusExit::Closed => return None,
        StatusExit::OpenWhatsNew => return show_whats_new(session, skin),
        StatusExit::OpenSettings => {}
    }
    match run_settings(session, backdrop, skin, context, settings, updates) {
        SettingsResult::Closed => None,
        SettingsResult::SwitchSkin(name) => Some(Outcome::SwitchSkin(name)),
        SettingsResult::StartSkinChat => Some(Outcome::SkinChat),
    }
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
    let shown = match settings.animations {
        true => "on",
        false => "off",
    };
    log_event(launcher_dir, &format!("settings animations={shown}"));
    picker.message = None;
    if let Err(error) = settings.save(launcher_dir) {
        picker.show_error(describe_save_failure(launcher_dir, &error));
    }
}
