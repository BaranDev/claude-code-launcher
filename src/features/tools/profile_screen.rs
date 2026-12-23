use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::ToolsEnd;
use super::text_input::ask_text;
use crate::account::read_known_limits;
use crate::app::{find_home_dir, find_main_claude_dir};
use crate::chats::{Chat, find_leaf};
use crate::features::picker::Outcome;
use crate::profiles::{AtLimit, Profile, Profiles};

const TITLE: &str = "Accounts";

fn describe_limits(profile: &Profile) -> String {
    let limits = read_known_limits(&profile.dir.join("launcher"));
    let parts: Vec<String> = [("5h", limits.five_hour), ("7d", limits.seven_day)]
        .into_iter()
        .filter_map(|(name, window)| Some(format!("{name} {}%", window?.used_percent)))
        .collect();
    parts.join("  ")
}

fn describe_profile(profile: &Profile, active_dir: &Path) -> ListEntry {
    let mark = match profile.dir == active_dir {
        true => "open now  ",
        false => "",
    };
    ListEntry::new(
        profile.name.clone(),
        format!("{mark}{}", describe_limits(profile)),
    )
}

fn describe_at_limit(at_limit: AtLimit) -> &'static str {
    match at_limit {
        AtLimit::Stay => "stay",
        AtLimit::Ask => "ask me to use the next account",
        AtLimit::Switch => "use the next account",
    }
}

fn accept_risk(stage: &mut Stage) -> bool {
    let screen = ListScreen::new(
        "Change accounts at a limit (experimental)",
        vec![
            "Several accounts are fine for work and home. Changing accounts to get around usage limits is a grey area in Anthropic's terms, and an account could be suspended.".to_string(),
            "The launcher only picks the folder a chat starts with. It never reads, copies or stores a login.".to_string(),
            "A folder with its own account never moves to another one.".to_string(),
        ],
        vec![
            ListEntry::new("Leave it off", ""),
            ListEntry::new("Turn it on", "I understand"),
        ],
    );
    run_list(stage, &screen, 0) == ListEnd::Picked(1)
}

fn cycle_at_limit(stage: &mut Stage, profiles: &mut Profiles) {
    profiles.at_limit = match profiles.at_limit {
        AtLimit::Stay if accept_risk(stage) => AtLimit::Ask,
        AtLimit::Ask => AtLimit::Switch,
        AtLimit::Stay | AtLimit::Switch => AtLimit::Stay,
    };
}

fn add_profile(
    stage: &mut Stage,
    profiles: &mut Profiles,
    main_launcher_dir: &Path,
) -> Result<Option<Profile>, String> {
    let question = [
        "A second Claude account gets its own login, settings and chats here.".to_string(),
        "Give it a name, such as Work.".to_string(),
    ];
    let Some(name) = ask_text(stage, TITLE, &question, "") else {
        return Ok(None);
    };
    let home = find_home_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let profile = profiles.add(&name, &home, main_launcher_dir)?;
    profiles.save(main_launcher_dir)?;
    Ok(Some(profile))
}

fn toggle_folder_rule(profiles: &mut Profiles, chat: &Chat, name: &str) {
    let folder = Path::new(&chat.dir);
    let is_set = profiles
        .folders
        .iter()
        .any(|rule| rule.folder == folder && rule.profile == name);
    profiles.set_folder_rule(folder, (!is_set).then_some(name));
}

fn build_screen(
    profiles: &Profiles,
    all: &[Profile],
    active_dir: &Path,
    chat: Option<&Chat>,
) -> ListScreen<'static> {
    let mut entries: Vec<ListEntry> = all
        .iter()
        .map(|profile| describe_profile(profile, active_dir))
        .collect();
    entries.push(ListEntry::new(
        "Add an account",
        "sign in with another Claude account",
    ));
    if all.len() > 1 {
        entries.push(ListEntry::new(
            "At a usage limit (experimental)",
            describe_at_limit(profiles.at_limit),
        ));
    }
    let rule = chat.map(|chat| {
        let leaf = find_leaf(&chat.dir);
        match profiles.find_rule_for(Path::new(&chat.dir)) {
            Some(name) => format!("New chats in {leaf} always use {name}."),
            None => format!("New chats in {leaf} use the account that is open."),
        }
    });
    let intro = std::iter::once("Work and home, each with its own login and chats.".to_string());
    ListScreen {
        enter_label: "open",
        keys: match chat {
            Some(_) => vec![('f', "always for this folder"), ('x', "remove")],
            None => vec![('x', "remove")],
        },
        ..ListScreen::new(TITLE, intro.chain(rule).collect(), entries)
    }
}

pub fn show_profiles(
    stage: &mut Stage,
    launcher_dir: &Path,
    chat: Option<&Chat>,
) -> Result<ToolsEnd, String> {
    let main_dir =
        find_main_claude_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let main_launcher_dir = main_dir.join("launcher");
    let active_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let mut profiles = Profiles::load(&main_launcher_dir);
    let mut selected = 0;
    loop {
        let all = profiles.list_all(&main_dir);
        let screen = build_screen(&profiles, &all, active_dir, chat);
        match run_list(stage, &screen, selected) {
            ListEnd::Closed => return Ok(ToolsEnd::Closed),
            ListEnd::Picked(index) if index < all.len() => {
                if all[index].dir == active_dir {
                    return Ok(ToolsEnd::Notice(format!("{} is open.", all[index].name)));
                }
                return Ok(ToolsEnd::Start(Outcome::InProfile {
                    dir: all[index].dir.clone(),
                    next: None,
                }));
            }
            ListEnd::Picked(index) if index == all.len() => {
                if let Some(profile) = add_profile(stage, &mut profiles, &main_launcher_dir)? {
                    let home = find_home_dir().unwrap_or_default();
                    return Ok(ToolsEnd::Start(Outcome::InProfile {
                        dir: profile.dir,
                        next: Some(Box::new(Outcome::NewChat {
                            dir: home.to_string_lossy().into_owned(),
                        })),
                    }));
                }
            }
            ListEnd::Picked(index) => {
                selected = index;
                cycle_at_limit(stage, &mut profiles);
                profiles.save(&main_launcher_dir)?;
            }
            ListEnd::Key('f', index) => {
                selected = index;
                if let (Some(chat), Some(profile)) = (chat, all.get(index)) {
                    toggle_folder_rule(&mut profiles, chat, &profile.name);
                    profiles.save(&main_launcher_dir)?;
                }
            }
            ListEnd::Key(_, index) => {
                let removable = all
                    .get(index)
                    .filter(|profile| index > 0 && profile.dir != active_dir);
                if let Some(profile) = removable {
                    let kept = profile.dir.display().to_string();
                    profiles.forget(&profile.name);
                    profiles.save(&main_launcher_dir)?;
                    return Ok(ToolsEnd::Notice(format!(
                        "{} is off the list. Its files stay in {kept}",
                        profile.name
                    )));
                }
            }
        }
    }
}
