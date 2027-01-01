use std::path::Path;

use crate::account::read_known_limits;
use crate::profiles::switch_request::SwitchRequest;
use crate::profiles::{
    MAIN_NAME, Profile, Profiles, find_shared_dir, list_known_accounts, remember_choice,
};

fn describe_account(profile: &Profile, is_main: bool, is_here: bool) -> String {
    let launcher_dir = profile.dir.join("launcher");
    let limits = read_known_limits(&launcher_dir);
    let mut facts = vec![profile.name.clone()];
    if is_main {
        facts.push("main".to_string());
    }
    if is_here {
        facts.push("used here".to_string());
    }
    for (name, window) in [("5h", limits.five_hour), ("7d", limits.seven_day)] {
        facts.extend(window.map(|window| format!("{name} {}%", window.used_percent)));
    }
    facts.join("   ")
}

pub fn list_from_command_line(launcher_dir: &Path) -> Result<String, String> {
    let lines: Vec<String> = list_known_accounts()
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let is_here = profile.dir.join("launcher") == launcher_dir;
            let is_main = index == 0 && profile.name != MAIN_NAME;
            describe_account(profile, is_main, is_here)
        })
        .collect();
    Ok(lines.join("\n"))
}

fn find_named(name: &str) -> Result<Profile, String> {
    let known = list_known_accounts();
    let names: Vec<String> = known.iter().map(|profile| profile.name.clone()).collect();
    known
        .into_iter()
        .find(|profile| profile.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            format!(
                "there is no account called {name}. You have {}",
                names.join(", ")
            )
        })
}

pub fn switch_from_command_line(launcher_dir: &Path, name: Option<&str>) -> Result<String, String> {
    let wanted = name.map(find_named).transpose()?;
    if list_known_accounts().len() < 2 {
        return Err("you have one account. Add another in Ctrl+O under Accounts".to_string());
    }
    let shown = match &wanted {
        Some(profile) => profile.name.clone(),
        None => "the next account".to_string(),
    };
    if let Some(profile) = &wanted {
        remember_choice(&profile.dir)?;
    }
    SwitchRequest {
        dir: wanted.map(|profile| profile.dir),
        asked_ms: jiff::Timestamp::now().as_millisecond(),
    }
    .save(launcher_dir)?;
    Ok(format!(
        "Open launcher windows switch to {shown} now. Open chats stay with their account."
    ))
}

pub fn set_main_from_command_line(launcher_dir: &Path, name: &str) -> Result<String, String> {
    let wanted = find_named(name)?;
    let shared = find_shared_dir(launcher_dir);
    let mut profiles = Profiles::load(&shared);
    profiles.set_main(&wanted.name);
    profiles.save(&shared)?;
    Ok(format!(
        "{} is your main account. It goes first when another one is at its limit.",
        profiles.find_name_of(&wanted.dir)
    ))
}
