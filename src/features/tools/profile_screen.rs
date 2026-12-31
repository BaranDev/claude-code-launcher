use std::fs;
use std::path::{Path, PathBuf};

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::ToolsEnd;
use super::text_input::{ask_text, draw_wait, show_message};
use crate::account::read_known_limits;
use crate::account::sign_in::{SignIn, read_sign_ins};
use crate::app::{find_home_dir, find_main_claude_dir};
use crate::chats::{Chat, find_leaf};
use crate::features::account_setup::settle_new_account;
use crate::features::picker::Outcome;
use crate::features::sign_in::sign_in;
use crate::profiles::{AtLimit, Profile, Profiles, remember_leaving_at_limit};

const TITLE: &str = "Accounts";
const SEVEN_DAYS: &str = "7 day";
const FIVE_HOURS: &str = "5 hour";

fn describe_limits(profile: &Profile) -> String {
    let limits = read_known_limits(&profile.dir.join("launcher"));
    let parts: Vec<String> = [("5h", limits.five_hour), ("7d", limits.seven_day)]
        .into_iter()
        .filter_map(|(name, window)| Some(format!("{name} {}%", window?.used_percent)))
        .collect();
    parts.join("  ")
}

pub(super) fn describe_login(login: Option<&SignIn>) -> &str {
    match login {
        None => "Claude did not answer",
        Some(login) if !login.is_signed_in => "not signed in, Enter signs in",
        Some(login) if login.email.is_empty() => "signed in",
        Some(login) => &login.email,
    }
}

fn describe_profile(profile: &Profile, login: Option<&SignIn>, active_dir: &Path) -> ListEntry {
    let mark = match profile.dir == active_dir {
        true => "open now",
        false => "",
    };
    let facts = [
        mark.to_string(),
        describe_login(login).to_string(),
        describe_limits(profile),
    ];
    let note: Vec<String> = facts.into_iter().filter(|fact| !fact.is_empty()).collect();
    ListEntry::new(profile.name.clone(), note.join("   "))
}

fn describe_at_limit(at_limit: AtLimit) -> &'static str {
    match at_limit {
        AtLimit::Stay => "do nothing",
        AtLimit::Ask => "show a message, you decide",
        AtLimit::Switch => "open the next one by itself (experimental)",
    }
}

fn accept_risk(stage: &mut Stage) -> bool {
    let screen = ListScreen::new(
        "Change accounts by itself (experimental)",
        vec![
            "Several accounts are fine for work and home. Changing accounts to get around usage limits is a grey area in Anthropic's terms, and an account could be suspended.".to_string(),
            "The launcher only picks the folder a chat starts with. It never reads, copies or stores a login.".to_string(),
            "Main always goes first when it has room. Open chats stay as they are, and a folder with its own account never moves to another one.".to_string(),
        ],
        vec![
            ListEntry::new("Leave it off", ""),
            ListEntry::new("Turn it on", "I understand"),
        ],
    );
    run_list(stage, &screen, 0) == ListEnd::Picked(1)
}

pub(super) fn parse_percent(typed: &str) -> Option<u8> {
    let digits = typed.trim().trim_end_matches('%').trim_end();
    digits.parse().ok().filter(|percent| *percent <= 100)
}

fn ask_percent(stage: &mut Stage, limit_name: &str, current: u8) -> Option<u8> {
    let mut typed = current.to_string();
    let mut lines = vec![
        format!("Open the next account when this much of the {limit_name} is used."),
        "Any number from 0 to 100.".to_string(),
    ];
    loop {
        typed = ask_text(stage, &format!("{limit_name} limit"), &lines, &typed)?;
        if let Some(percent) = parse_percent(&typed) {
            return Some(percent);
        }
        lines[1] = format!("{typed} does not work. Type a number from 0 to 100.");
    }
}

fn change_percent(stage: &mut Stage, limit_name: &str, percent: &mut u8) {
    if let Some(chosen) = ask_percent(stage, limit_name, *percent) {
        *percent = chosen;
    }
}

fn ask_switch_points(stage: &mut Stage, profiles: &mut Profiles) {
    let points = &mut profiles.switch_at;
    change_percent(stage, SEVEN_DAYS, &mut points.seven_day_percent);
    change_percent(stage, FIVE_HOURS, &mut points.five_hour_percent);
}

fn cycle_at_limit(stage: &mut Stage, profiles: &mut Profiles) {
    profiles.at_limit = match profiles.at_limit {
        AtLimit::Ask if accept_risk(stage) => {
            ask_switch_points(stage, profiles);
            AtLimit::Switch
        }
        AtLimit::Ask | AtLimit::Switch => AtLimit::Stay,
        AtLimit::Stay => AtLimit::Ask,
    };
}

fn toggle_folder_rule(profiles: &mut Profiles, chat: &Chat, name: &str) {
    let folder = Path::new(&chat.dir);
    let is_set = profiles
        .folders
        .iter()
        .any(|rule| rule.folder == folder && rule.profile == name);
    profiles.set_folder_rule(folder, (!is_set).then_some(name));
}

pub(super) fn build_screen(
    profiles: &Profiles,
    accounts: &[(Profile, Option<SignIn>)],
    active_dir: &Path,
    chat: Option<&Chat>,
) -> ListScreen<'static> {
    let mut entries: Vec<ListEntry> = accounts
        .iter()
        .map(|(profile, login)| describe_profile(profile, login.as_ref(), active_dir))
        .collect();
    entries.push(ListEntry::new(
        "Add an account",
        "sign in with another Claude account",
    ));
    if accounts.len() > 1 {
        entries.push(ListEntry::new(
            "At the limit",
            describe_at_limit(profiles.at_limit),
        ));
    }
    if accounts.len() > 1 && profiles.at_limit == AtLimit::Switch {
        let points = profiles.switch_at;
        for (name, percent) in [
            (SEVEN_DAYS, points.seven_day_percent),
            (FIVE_HOURS, points.five_hour_percent),
        ] {
            let label = format!("  {name} limit");
            entries.push(ListEntry::new(label, format!("switch at {percent}%")));
        }
    }
    let rule = chat.map(|chat| {
        let leaf = find_leaf(&chat.dir);
        match profiles.find_rule_for(Path::new(&chat.dir)) {
            Some(name) => format!("New chats in {leaf} always use {name}."),
            None => format!("New chats in {leaf} use the account that is open."),
        }
    });
    let intro = std::iter::once("Work and home, each with its own login and chats.".to_string());
    let mut keys = vec![('l', "sign in"), ('x', "remove")];
    if chat.is_some() {
        keys.insert(0, ('f', "this folder"));
    }
    ListScreen {
        enter_label: "open",
        keys,
        ..ListScreen::new(TITLE, intro.chain(rule).collect(), entries)
    }
}

struct AccountsPage<'a> {
    main_dir: PathBuf,
    active_dir: &'a Path,
    launcher_dir: &'a Path,
    profiles: Profiles,
    logins: Vec<Option<SignIn>>,
    notice: Option<String>,
}

impl AccountsPage<'_> {
    fn save(&self) -> Result<(), String> {
        self.profiles.save(&self.main_dir.join("launcher"))
    }

    fn look_up_logins(&mut self, stage: &mut Stage) {
        draw_wait(
            stage,
            TITLE,
            "Asking Claude who is signed in...".to_string(),
        );
        let all = self.profiles.list_all(&self.main_dir);
        let dirs: Vec<PathBuf> = all.into_iter().map(|profile| profile.dir).collect();
        self.logins = read_sign_ins(&dirs);
    }

    fn list_accounts(&self) -> Vec<(Profile, Option<SignIn>)> {
        let logins = self.logins.iter().cloned().chain(std::iter::repeat(None));
        let all = self.profiles.list_all(&self.main_dir);
        all.into_iter().zip(logins).collect()
    }

    fn find_same_login(&self, login: &SignIn, dir: &Path) -> Option<String> {
        self.list_accounts()
            .into_iter()
            .filter(|(profile, _)| profile.dir != dir)
            .find(|(_, other)| {
                other
                    .as_ref()
                    .is_some_and(|other| login.is_same_login(other))
            })
            .map(|(profile, _)| profile.name)
    }

    fn sign_in_to(&mut self, stage: &mut Stage, profile: &Profile) -> bool {
        let name = &profile.name;
        let lines = match sign_in(stage, self.launcher_dir, &profile.dir) {
            Err(problem) => vec![format!("{name} is not signed in, {problem}.")],
            Ok(login) => match self.find_same_login(&login, &profile.dir) {
                None => {
                    self.notice = Some(format!("{name} is signed in as {}.", login.email));
                    if let Err(problem) = settle_new_account(stage, &self.main_dir, profile) {
                        self.notice = Some(format!("{name} is signed in, but {problem}."));
                    }
                    return true;
                }
                Some(other) => vec![
                    format!("{name} and {other} now use the same login, {}.", login.email),
                    "Your browser was still signed in there. Sign out of claude.ai or use a private window, then press l on the account to sign in again.".to_string(),
                ],
            },
        };
        show_message(stage, TITLE, lines);
        false
    }

    fn add_account(&mut self, stage: &mut Stage) -> Result<(), String> {
        let question = [
            "Give it a name, such as Work.".to_string(),
            "Your browser opens next. Sign in there with the other Claude account, and it is saved here.".to_string(),
        ];
        let Some(name) = ask_text(stage, TITLE, &question, "") else {
            return Ok(());
        };
        let home = find_home_dir().ok_or_else(|| "could not find your home folder".to_string())?;
        let known = self.profiles.clone();
        let had_folder = self.profiles.find_new_dir(&name, &home).is_dir();
        let profile = self.profiles.add(&name, &home)?;
        if self.sign_in_to(stage, &profile) {
            return self.save();
        }
        self.profiles = known;
        if !had_folder {
            let _ = fs::remove_dir_all(&profile.dir);
        }
        Ok(())
    }

    fn open_account(
        &mut self,
        stage: &mut Stage,
        (profile, login): &(Profile, Option<SignIn>),
    ) -> Option<ToolsEnd> {
        let is_signed_out = login.as_ref().is_some_and(|login| !login.is_signed_in);
        if is_signed_out {
            self.sign_in_to(stage, profile);
            self.look_up_logins(stage);
            return None;
        }
        if profile.dir == self.active_dir {
            self.notice = Some(format!("{} is open.", profile.name));
            return None;
        }
        remember_leaving_at_limit(false);
        Some(ToolsEnd::Start(Outcome::InProfile {
            dir: profile.dir.clone(),
            next: None,
        }))
    }

    fn remove_account(&mut self, index: usize, profile: &Profile) -> Result<(), String> {
        if index == 0 || profile.dir == self.active_dir {
            self.notice = Some(format!("{} can not go off the list now.", profile.name));
            return Ok(());
        }
        self.profiles.forget(&profile.name);
        self.logins.remove(index);
        self.notice = Some(format!(
            "{} is off the list. Its files stay in {}",
            profile.name,
            profile.dir.display()
        ));
        self.save()
    }
}

pub fn show_profiles(
    stage: &mut Stage,
    launcher_dir: &Path,
    chat: Option<&Chat>,
) -> Result<ToolsEnd, String> {
    let main_dir =
        find_main_claude_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let mut page = AccountsPage {
        profiles: Profiles::load(&main_dir.join("launcher")),
        active_dir: launcher_dir.parent().unwrap_or(launcher_dir),
        main_dir,
        launcher_dir,
        logins: Vec::new(),
        notice: None,
    };
    page.look_up_logins(stage);
    let mut selected = 0;
    loop {
        let accounts = page.list_accounts();
        let mut screen = build_screen(&page.profiles, &accounts, page.active_dir, chat);
        screen.intro.extend(page.notice.take());
        let end = run_list(stage, &screen, selected);
        if let ListEnd::Picked(index) | ListEnd::Key(_, index) = end {
            selected = index;
        }
        let account = accounts.get(selected);
        match (end, account) {
            (ListEnd::Closed, _) => return Ok(ToolsEnd::Closed),
            (ListEnd::Picked(_), Some(account)) => {
                if let Some(end) = page.open_account(stage, account) {
                    return Ok(end);
                }
            }
            (ListEnd::Picked(index), None) if index == accounts.len() => {
                page.add_account(stage)?;
                page.look_up_logins(stage);
            }
            (ListEnd::Picked(index), None) => {
                let points = &mut page.profiles.switch_at;
                match index - accounts.len() {
                    1 => cycle_at_limit(stage, &mut page.profiles),
                    2 => change_percent(stage, SEVEN_DAYS, &mut points.seven_day_percent),
                    _ => change_percent(stage, FIVE_HOURS, &mut points.five_hour_percent),
                }
                page.save()?;
            }
            (ListEnd::Key('f', _), Some((profile, _))) => {
                if let Some(chat) = chat {
                    toggle_folder_rule(&mut page.profiles, chat, &profile.name);
                    page.save()?;
                }
            }
            (ListEnd::Key('l', _), Some((profile, _))) => {
                page.sign_in_to(stage, profile);
                page.look_up_logins(stage);
            }
            (ListEnd::Key(..), Some((profile, _))) => page.remove_account(selected, profile)?,
            (ListEnd::Key(..), None) => {}
        }
    }
}
