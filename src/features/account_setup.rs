use std::path::Path;

use crate::app::find_main_claude_dir;
use crate::chats::retention::{
    LONG_KEEP_DAYS, describe_keep_days, raise_keep_days, read_keep_limit,
};
use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::log::log_event;
use crate::profiles::own_settings::{
    copy_settings, has_settings, is_settled, list_accounts_to_protect, loses_old_chats,
    mark_settled, start_own_settings,
};
use crate::profiles::shared_setup::refresh_shared_setup;
use crate::profiles::{Profile, Profiles, find_first_dir, remember_setup_choice};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

fn describe_setup(name: &str) -> String {
    format!(
        "Claude works the same in {name} too, with your status line, permissions, hooks, plugins, skills, rules, MCP servers and trusted folders. Changes follow when you switch. Your logins stay apart."
    )
}

fn build_share_screen<'a>(title: &'a str, (name, main): (&str, &str)) -> ListScreen<'a> {
    ListScreen {
        close_label: "ask next time",
        ..ListScreen::new(
            title,
            vec![
                describe_setup(name),
                format!("What you already changed in {name} stays. Nothing changes in {main}."),
            ],
            vec![
                ListEntry::new(format!("Same as {main}"), "nothing to set up again"),
                ListEntry::new("Its own setup", "leaves it as it is"),
            ],
        )
    }
}

fn build_settings_screen<'a>(
    title: &'a str,
    (name, main): (&str, &str),
    has_own: bool,
) -> ListScreen<'a> {
    let own = match has_own {
        true => "leaves them as they are",
        false => "starts with the standard ones",
    };
    ListScreen {
        close_label: "its own settings",
        ..ListScreen::new(
            title,
            vec![
                format!(
                    "{name} can use everything you have in {main}. That copies your skins, your choices in Ctrl+O and how long chats are kept."
                ),
                describe_setup(name),
            ],
            vec![
                ListEntry::new(format!("Same as {main}"), "and the same Claude setup"),
                ListEntry::new("Its own settings", own),
            ],
        )
    }
}

fn build_keep_screen(names: &str, days: i64) -> ListScreen<'static> {
    ListScreen {
        close_label: "change nothing",
        ..ListScreen::new(
            "Keep your chats",
            vec![
                format!(
                    "Claude deletes chats in {names} you have not used for 30 days, and it does not tell you."
                ),
                format!("Keep them for {} instead?", describe_keep_days(days)),
            ],
            vec![
                ListEntry::new("Keep my chats", "changes one number in Claude's settings"),
                ListEntry::new("Change nothing", ""),
            ],
        )
    }
}

fn ask_to_keep(stage: &mut Stage, names: &str, days: i64) -> bool {
    run_list(stage, &build_keep_screen(names, days), 0) == ListEnd::Picked(0)
}

pub fn settle_new_account(
    stage: &mut Stage,
    main: &Profile,
    profile: &Profile,
) -> Result<Option<bool>, String> {
    let (main_dir, dir) = (&main.dir, &profile.dir);
    if dir == main_dir || is_settled(dir) {
        return Ok(None);
    }
    let title = format!("Same settings as {}?", main.name);
    let screen = build_settings_screen(&title, (&profile.name, &main.name), has_settings(dir));
    let is_same = run_list(stage, &screen, 0) == ListEnd::Picked(0);
    log_event(
        &main_dir.join("launcher"),
        &format!("account_settings same={is_same}"),
    );
    if is_same {
        return copy_settings(main_dir, dir).map(|()| Some(true));
    }
    start_own_settings(main_dir, dir)?;
    if loses_old_chats(dir) && ask_to_keep(stage, &profile.name, LONG_KEEP_DAYS) {
        raise_keep_days(dir, LONG_KEEP_DAYS)?;
    }
    Ok(Some(false))
}

pub fn ask_to_share_setup_once(
    session: &mut Session,
    (colors, painter): (&Colors, &Painter),
    launcher_dir: &Path,
) -> Option<String> {
    let (first, dir) = (find_first_dir()?, launcher_dir.parent()?);
    let profiles = Profiles::load(&first.join("launcher"));
    let is_other = profiles.others.iter().any(|profile| profile.dir == dir);
    if first == dir || !is_other || profiles.shares_setup(dir).is_some() {
        return None;
    }
    let (name, main) = (profiles.find_name_of(dir), profiles.find_name_of(&first));
    let title = format!("Same Claude setup as {main}?");
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    let end = run_list(&mut stage, &build_share_screen(&title, (&name, &main)), 0);
    let ListEnd::Picked(index) = end else {
        return None;
    };
    if let Err(problem) = remember_setup_choice(dir, index == 0) {
        return Some(format!("claude-launcher: {problem}"));
    }
    refresh_shared_setup(dir);
    None
}

pub fn protect_other_accounts_once(
    session: &mut Session,
    (colors, painter): (&Colors, &Painter),
    launcher_dir: &Path,
) -> Option<String> {
    let main_dir = find_main_claude_dir()?;
    if launcher_dir.parent() != Some(main_dir.as_path()) {
        return None;
    }
    let accounts = list_accounts_to_protect(&Profiles::load(launcher_dir), &main_dir);
    if accounts.is_empty() {
        return None;
    }
    let names: Vec<&str> = accounts
        .iter()
        .map(|profile| profile.name.as_str())
        .collect();
    let days = read_keep_limit(&main_dir).days;
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    let should_keep = ask_to_keep(&mut stage, &names.join(" and "), days);
    log_event(launcher_dir, &format!("keep_other_chats {should_keep}"));
    let settle = |profile: &Profile| {
        if should_keep {
            raise_keep_days(&profile.dir, days)?;
        }
        mark_settled(&profile.dir)
    };
    let problem = accounts.iter().find_map(|profile| settle(profile).err())?;
    Some(format!("claude-launcher: could not keep chats, {problem}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::tools::list_screen::place_list;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    #[test]
    fn both_questions_fit_every_size_and_say_what_they_change() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = builtin_skin().colors;
        let screens = [
            build_settings_screen("Same settings as Main?", ("Work", "Main"), false),
            build_keep_screen("Work and Shop", LONG_KEEP_DAYS),
            build_share_screen("Same Claude setup as Main?", ("Work", "Main")),
        ];
        let place = |screen: &ListScreen, size| {
            place_list(screen, screen.title, 0, size, &colors, &painter).rows
        };
        assert!(
            place(&screens[0], (140, 30))
                .join("\n")
                .contains("Same as Main")
        );
        assert!(
            place(&screens[1], (140, 30))
                .join("\n")
                .contains("10 years")
        );
        for screen in &screens {
            for width in 1..=100 {
                for height in 1..=20 {
                    assert!(place(screen, (width, height)).len() <= height);
                }
            }
        }
    }
}
