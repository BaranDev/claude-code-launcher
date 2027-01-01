use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::text_input::show_message;
use crate::account::limits::UsageLimits;
use crate::account::sign_in::read_usable_limits;
use crate::app::find_main_claude_dir;
use crate::chats::Chat;
use crate::features::account_switch::{AccountSwitch, Reason};
use crate::features::picker::Outcome;
use crate::log::log_event;
use crate::profiles::choose::{FullLimit, is_out_of_room};
use crate::profiles::{
    AtLimit, Profile, Profiles, copy_chat_to, remember_choice, remember_leaving_at_limit,
};

fn wrap_in_profile(profile: &Profile, outcome: Outcome) -> Outcome {
    Outcome::InProfile {
        dir: profile.dir.clone(),
        next: Some(Box::new(outcome)),
    }
}

fn accept_profile(stage: &mut Stage, active: &str, limit: FullLimit, profile: &Profile) -> bool {
    let screen = ListScreen::new(
        "Usage limit",
        vec![format!(
            "{} Continue with {}?",
            limit.describe(active),
            profile.name
        )],
        vec![
            ListEntry::new(format!("Continue with {}", profile.name), ""),
            ListEntry::new(format!("Stay with {active}"), ""),
        ],
    );
    run_list(stage, &screen, 0) == ListEnd::Picked(0)
}

fn copy_if_resumed(outcome: &Outcome, chats: &[Chat], profile: &Profile) -> Result<(), String> {
    let Outcome::Resume { id, .. } = outcome else {
        return Ok(());
    };
    match chats.iter().find(|chat| &chat.id == id) {
        Some(chat) => copy_chat_to(&chat.transcript, profile),
        None => Ok(()),
    }
}

pub fn choose_profile(
    stage: &mut Stage,
    chats: &[Chat],
    launcher_dir: &Path,
    (limits, switch): (&UsageLimits, &mut AccountSwitch),
    outcome: Outcome,
) -> Outcome {
    let (folder, is_new) = match &outcome {
        Outcome::NewChat { dir } | Outcome::Worktree { dir } => (dir.clone(), true),
        Outcome::Resume { dir, .. } => (dir.clone(), false),
        _ => return outcome,
    };
    let Some(main_dir) = find_main_claude_dir() else {
        return outcome;
    };
    let profiles = Profiles::load(&main_dir.join("launcher"));
    if profiles.others.is_empty() {
        return outcome;
    }
    let folder = Path::new(&folder);
    let active_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let ruled = profiles
        .find_profile_for_folder(folder, active_dir, &main_dir)
        .filter(|_| is_new);
    if let Some(profile) = ruled {
        return wrap_in_profile(&profile, outcome);
    }
    let is_automatic = profiles.at_limit == AtLimit::Switch;
    let may_offer = |limit: &FullLimit| is_automatic || !switch.has_refused(Reason::Full(*limit));
    let Some(limit) = profiles.find_switch_reason(limits).filter(may_offer) else {
        return outcome;
    };
    let is_stuck = is_out_of_room(limits);
    let next = profiles.find_profile_with_room(folder, active_dir, &main_dir, is_stuck, &|dir| {
        read_usable_limits(dir, false)
    });
    let Some(profile) = next else {
        return outcome;
    };
    let active = profiles.find_name_of(active_dir);
    if !is_automatic && !accept_profile(stage, &active, limit, &profile) {
        switch.refuse_reason(Reason::Full(limit));
        return outcome;
    }
    if let Err(problem) = copy_if_resumed(&outcome, chats, &profile) {
        show_message(
            stage,
            "Usage limit",
            vec![format!("Stays with {active}, {problem}.")],
        );
        return outcome;
    }
    if !is_automatic {
        let _ = remember_choice(&profile.dir);
    }
    log_event(launcher_dir, "profile_switch reason=limit");
    remember_leaving_at_limit(true);
    wrap_in_profile(&profile, outcome)
}
