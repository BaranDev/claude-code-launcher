use std::path::Path;

use super::Outcome;
use super::{Action, Picker};
use crate::features::chat_tabs::host::TabHost;
use crate::features::panel::StatusContext;
use crate::features::settings_panel::{SettingsResult, ToolOpener, run_settings};
use crate::features::status::{StatusExit, run_status};
use crate::features::tools::ToolsEnd;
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
            | Action::SaveTabs
            | Action::OpenTabSet(_)
            | Action::AskNewFolder(_)
            | Action::SearchInside(_)
            | Action::ReplayIntro => None,
        }
    }
}

fn run_status_first(
    session: &mut Session,
    skin: &Skin,
    launcher_dir: &Path,
    first: Panel,
) -> StatusExit {
    match first {
        Panel::Status => run_status(session, skin, launcher_dir),
        Panel::Settings => StatusExit::OpenSettings,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PanelsEnd {
    Closed,
    Leave(Outcome),
    LeaveNewView,
    Tool(ToolsEnd),
}

fn show_whats_new(session: &mut Session, skin: &Skin) -> PanelsEnd {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    show_current_whats_new(session, &skin.colors, &painter);
    PanelsEnd::Closed
}

pub(super) fn run_panels(
    session: &mut Session,
    skin: &Skin,
    context: &StatusContext,
    settings: &mut Settings,
    updates: &mut UpdateSession,
    (first, open_chats): (Panel, usize),
    open_tool: &mut ToolOpener,
) -> PanelsEnd {
    let exit = run_status_first(session, skin, context.launcher_dir, first);
    match exit {
        StatusExit::Closed => return PanelsEnd::Closed,
        StatusExit::OpenWhatsNew => return show_whats_new(session, skin),
        StatusExit::OpenSettings => {}
    }
    let input = (settings, open_chats);
    match run_settings(session, skin, context, input, updates, open_tool) {
        SettingsResult::Closed => PanelsEnd::Closed,
        SettingsResult::Tool(end) => PanelsEnd::Tool(end),
        SettingsResult::LeaveNewView => PanelsEnd::LeaveNewView,
        SettingsResult::SwitchSkin(name) => PanelsEnd::Leave(Outcome::SwitchSkin(name)),
        SettingsResult::StartSkinChat => PanelsEnd::Leave(Outcome::SkinChat),
    }
}

pub(super) fn switch_to_old_view(
    session: &mut Session,
    picker: &mut Picker,
    settings: &mut Settings,
    launcher_dir: &Path,
    tabs: &mut TabHost,
) {
    session.clear();
    if !tabs.leave_new_view(session) {
        if let Some(notice) = tabs.notice.take() {
            picker.show_error(notice);
        }
        return;
    }
    settings.new_view = false;
    log_event(launcher_dir, "settings new_view=off");
    match settings.save(launcher_dir) {
        Ok(()) => picker.show_notice("The old view is back. Ctrl+O switches again."),
        Err(error) => picker.show_error(describe_save_failure(launcher_dir, &error)),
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
