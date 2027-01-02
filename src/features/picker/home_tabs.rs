use std::path::Path;

use super::organize_keys::load_organization;
use super::run::{refresh_expiring, reload_chats};
use super::saved_tabs::load_tab_sets;
use super::{Action, Outcome, Picker};
use crate::chats::Chat;
use crate::features::chat_tabs::home::{HomeStep, VisitEnd};
use crate::features::chat_tabs::host::TabHost;
use crate::term::input::Input;
use crate::term::session::Session;

pub(super) enum TabsStep {
    NotMine,
    Redraw,
    Restart,
    Leave(Outcome),
}

fn show_notice(picker: &mut Picker, tabs: &mut TabHost) {
    if let Some(notice) = tabs.notice.take() {
        picker.show_error(notice);
    }
}

pub(super) fn visit(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &mut TabHost,
) -> TabsStep {
    let opened = picker.selected_key(chats);
    if tabs.visit_chats(session) == VisitEnd::Quit {
        return TabsStep::Leave(Outcome::Quit);
    }
    tabs.look_up_sessions();
    reload_chats(chats, launcher_dir);
    picker.measure_chats();
    refresh_expiring(chats, launcher_dir);
    picker.organization = load_organization(launcher_dir, chats);
    picker.tab_sets = load_tab_sets(launcher_dir, chats);
    picker.refresh_after_visit(chats, opened);
    show_notice(picker, tabs);
    TabsStep::Restart
}

fn save_tabs(
    session: &mut Session,
    picker: &mut Picker,
    chats: &[Chat],
    launcher_dir: &Path,
    tabs: &mut TabHost,
) -> TabsStep {
    let opened = picker.selected_key(chats);
    let popup = tabs.save_open_tabs(session);
    popup.into_iter().for_each(|popup| tabs.popups.show(popup));
    picker.tab_sets = load_tab_sets(launcher_dir, chats);
    picker.refresh_rows(chats, opened);
    TabsStep::Restart
}

fn open_set(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &mut TabHost,
    name: &str,
) -> TabsStep {
    let Some(set) = picker.tab_sets.find(name) else {
        return TabsStep::Redraw;
    };
    if tabs.open_tab_set(session, set, chats) && !picker.should_stay_home {
        return visit(session, picker, chats, launcher_dir, tabs);
    }
    let popup = tabs.next_popup.take();
    popup.into_iter().for_each(|popup| tabs.popups.show(popup));
    TabsStep::Restart
}

pub(super) fn run_set_action(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &mut TabHost,
    action: &Action,
) -> TabsStep {
    match action {
        Action::OpenTabSet(name) => open_set(session, picker, chats, launcher_dir, tabs, name),
        _ => save_tabs(session, picker, chats, launcher_dir, tabs),
    }
}

pub(super) fn take_tab_input(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &mut TabHost,
    input: &Input,
) -> TabsStep {
    let step = tabs.take_home_input(input);
    if !matches!(step, HomeStep::NotMine | HomeStep::Redraw) {
        picker.drop_questions();
    }
    match step {
        HomeStep::NotMine => TabsStep::NotMine,
        HomeStep::Redraw => TabsStep::Redraw,
        HomeStep::ShowChats => visit(session, picker, chats, launcher_dir, tabs),
        HomeStep::AskList => match tabs.pick_from_list(session) {
            true => visit(session, picker, chats, launcher_dir, tabs),
            false => TabsStep::Redraw,
        },
        HomeStep::AskSave => save_tabs(session, picker, chats, launcher_dir, tabs),
        HomeStep::AskClose(id) => {
            tabs.close_with_question(session, id);
            show_notice(picker, tabs);
            TabsStep::Restart
        }
        HomeStep::Quit => settle_outcome(session, picker, chats, launcher_dir, tabs, Outcome::Quit),
    }
}

impl Outcome {
    fn find_chat_id(&self) -> Option<&str> {
        match self {
            Outcome::Resume { id, .. } | Outcome::Attach { id, .. } => Some(id),
            _ => None,
        }
    }
}

pub(super) fn settle_outcome(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &mut TabHost,
    outcome: Outcome,
) -> TabsStep {
    match outcome {
        Outcome::InProfile { dir, next } if tabs.is_on => {
            tabs.next_start = next.map(|next| *next);
            TabsStep::Leave(Outcome::InProfile { dir, next: None })
        }
        Outcome::Leave | Outcome::Quit | Outcome::Update { .. } | Outcome::InProfile { .. } => {
            if tabs.may_quit(session) {
                return TabsStep::Leave(outcome);
            }
            show_notice(picker, tabs);
            TabsStep::Restart
        }
        Outcome::Restart => match tabs.close_for_restart(session) {
            Ok(()) => TabsStep::Leave(outcome),
            Err(reason) => {
                picker.show_warning(reason);
                TabsStep::Restart
            }
        },
        Outcome::SwitchSkin(_) => TabsStep::Leave(outcome),
        _ if !tabs.is_on => TabsStep::Leave(tabs.follow_background(outcome, chats)),
        _ => match tabs.open_chat(&outcome, chats) {
            Ok(_) if picker.should_stay_home => {
                if picker.is_folder_view {
                    picker.show_every_chat(chats, None);
                }
                tabs.refresh_sessions();
                TabsStep::Restart
            }
            Ok(_) => {
                picker.show_every_chat(chats, outcome.find_chat_id());
                visit(session, picker, chats, launcher_dir, tabs)
            }
            Err(message) => {
                picker.show_error(message);
                TabsStep::Restart
            }
        },
    }
}
