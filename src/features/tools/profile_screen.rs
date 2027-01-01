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
use crate::features::account_switch::SwitchOffer;
use crate::features::picker::Outcome;
use crate::features::sign_in::sign_in;
use crate::profiles::{
    AtLimit, MAIN_NAME, Profile, Profiles, remember_choice, remember_leaving_at_limit,
};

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

fn describe_profile(
    profile: &Profile,
    login: Option<&SignIn>,
    active_dir: &Path,
    is_main: bool,
) -> ListEntry {
    let show = |is_so: bool, mark: &str| match is_so {
        true => mark.to_string(),
        false => String::new(),
    };
    let facts = [
        show(is_main && profile.name != MAIN_NAME, "main"),
        show(profile.dir == active_dir, "open now"),
        describe_login(login).to_string(),
        describe_limits(profile),
    ];
    let note: Vec<String> = facts.into_iter().filter(|fact| !fact.is_empty()).collect();
    ListEntry::new(profile.name.clone(), note.join("   "))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LimitRow {
    AutoSwitch,
    Message,
    SevenDays,
    FiveHours,
}

fn list_limit_rows(at_limit: AtLimit) -> &'static [LimitRow] {
    use LimitRow::{AutoSwitch, FiveHours, Message, SevenDays};
    match at_limit {
        AtLimit::Switch => &[AutoSwitch, SevenDays, FiveHours],
        AtLimit::Ask => &[AutoSwitch, Message, SevenDays, FiveHours],
        AtLimit::Stay => &[AutoSwitch, Message],
    }
}

fn describe_limit_row(row: LimitRow, profiles: &Profiles) -> ListEntry {
    let points = profiles.switch_at;
    let describe_point = |name: &str, percent: u8| {
        ListEntry::new(format!("  {name} limit"), format!("full at {percent}%"))
    };
    match (row, profiles.at_limit) {
        (LimitRow::AutoSwitch, AtLimit::Switch) => {
            ListEntry::new("Auto switch", "on, 5 seconds to stop it (experimental)")
        }
        (LimitRow::AutoSwitch, _) => ListEntry::new("Auto switch", "off"),
        (LimitRow::Message, AtLimit::Stay) => ListEntry::new("Limit message", "off"),
        (LimitRow::Message, _) => ListEntry::new("Limit message", "on, you decide"),
        (LimitRow::SevenDays, _) => describe_point(SEVEN_DAYS, points.seven_day_percent),
        (LimitRow::FiveHours, _) => describe_point(FIVE_HOURS, points.five_hour_percent),
    }
}

fn accept_risk(stage: &mut Stage) -> bool {
    let screen = ListScreen::new(
        "Auto switch (experimental)",
        vec![
            "Several accounts are fine for work and home. Anthropic's terms do not allow getting around usage limits, and an account that is used for that can be suspended.".to_string(),
            "When the open account is full, a message counts down 5 seconds and then the next account opens. Click it, or press F2 then C, and auto switch is off until you turn it on again.".to_string(),
            "Your main account goes first when it has room. A folder with its own account never moves to another one. The launcher never reads, copies or stores a login.".to_string(),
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
        format!("An account counts as full at this much of its {limit_name} limit."),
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

fn change_limit_row(stage: &mut Stage, row: LimitRow, profiles: &mut Profiles) {
    let points = &mut profiles.switch_at;
    match (row, profiles.at_limit) {
        (LimitRow::AutoSwitch, AtLimit::Switch) | (LimitRow::Message, AtLimit::Stay) => {
            profiles.at_limit = AtLimit::Ask;
        }
        (LimitRow::AutoSwitch, _) if accept_risk(stage) => profiles.at_limit = AtLimit::Switch,
        (LimitRow::AutoSwitch, _) => {}
        (LimitRow::Message, _) => profiles.at_limit = AtLimit::Stay,
        (LimitRow::SevenDays, _) => {
            change_percent(stage, SEVEN_DAYS, &mut points.seven_day_percent);
        }
        (LimitRow::FiveHours, _) => {
            change_percent(stage, FIVE_HOURS, &mut points.five_hour_percent);
        }
    }
}

fn has_own_rule(profiles: &Profiles, folder: &Path, name: &str) -> bool {
    let mut rules = profiles.folders.iter();
    rules.any(|rule| rule.folder == folder && rule.profile == name)
}

fn toggle_folder_rule(profiles: &mut Profiles, chat: &Chat, name: &str) {
    let folder = Path::new(&chat.dir);
    let is_set = has_own_rule(profiles, folder, name);
    profiles.set_folder_rule(folder, (!is_set).then_some(name));
}

fn describe_folder_rule(
    profiles: &Profiles,
    accounts: &[(Profile, Option<SignIn>)],
    chat: &Chat,
) -> String {
    let leaf = find_leaf(&chat.dir);
    let folder = Path::new(&chat.dir);
    let Some(name) = profiles.find_rule_for(folder) else {
        return format!(
            "New chats in {leaf} use the account that is open. Press F on an account to always use it there."
        );
    };
    let is_signed_out = accounts.iter().any(|(profile, login)| {
        profile.name == name && login.as_ref().is_some_and(|login| !login.is_signed_in)
    });
    let warning = match is_signed_out {
        true => ", which is not signed in",
        false => "",
    };
    let way_out = match has_own_rule(profiles, folder, name) {
        true => format!("Press F on {name} to stop that."),
        false => "Press F on another account to use that one.".to_string(),
    };
    format!("New chats in {leaf} always use {name}{warning}. {way_out}")
}

pub(super) fn build_screen(
    profiles: &Profiles,
    accounts: &[(Profile, Option<SignIn>)],
    active_dir: &Path,
    chat: Option<&Chat>,
) -> ListScreen<'static> {
    let has_several = accounts.len() > 1;
    let chat = chat.filter(|_| has_several);
    let mut entries: Vec<ListEntry> = accounts
        .iter()
        .enumerate()
        .map(|(index, (profile, login))| {
            describe_profile(
                profile,
                login.as_ref(),
                active_dir,
                has_several && index == 0,
            )
        })
        .collect();
    entries.push(ListEntry::new(
        "Add an account",
        "sign in with another Claude account",
    ));
    if has_several {
        let rows = list_limit_rows(profiles.at_limit).iter();
        entries.extend(rows.map(|row| describe_limit_row(*row, profiles)));
    }
    let rule = chat.map(|chat| describe_folder_rule(profiles, accounts, chat));
    let intro = std::iter::once(
        "Each account has its own login and limits. Your chats show in all of them.".to_string(),
    );
    let keys = [
        (has_several, 'm', "set main"),
        (true, 'r', "rename"),
        (chat.is_some(), 'f', "always use here"),
        (has_several, 's', "share setup"),
        (true, 'l', "sign in"),
        (has_several, 'x', "remove"),
    ];
    let keys = keys.into_iter().filter(|(is_useful, ..)| *is_useful);
    ListScreen {
        enter_label: "open",
        keys: keys.map(|(_, key, label)| (key, label)).collect(),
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

    fn settle(&mut self, stage: &mut Stage, profile: &Profile) -> Result<(), String> {
        if profile.dir == self.main_dir {
            return Ok(());
        }
        let main = self.profiles.find_main_profile(&self.main_dir);
        if let Some(is_shared) = settle_new_account(stage, &main, profile)? {
            self.profiles.set_shares_setup(&profile.dir, is_shared);
        }
        Ok(())
    }

    fn set_main(&mut self, (profile, login): &(Profile, Option<SignIn>)) -> Result<(), String> {
        let name = &profile.name;
        if login.as_ref().is_some_and(|login| !login.is_signed_in) {
            self.notice = Some(format!(
                "{name} is not signed in. Press L to sign in first."
            ));
            return Ok(());
        }
        let known = self.list_accounts();
        self.profiles.set_main(name);
        let all = self.profiles.list_all(&self.main_dir);
        let find_login = |profile: Profile| {
            let same = known.iter().find(|(known, _)| known.dir == profile.dir);
            same.and_then(|(_, login)| login.clone())
        };
        self.logins = all.into_iter().map(find_login).collect();
        let name = self.profiles.find_name_of(&profile.dir);
        self.notice = Some(format!(
            "{name} is your main account. It goes first when another one is at its limit."
        ));
        self.save()
    }

    fn toggle_shared_setup(&mut self, profile: &Profile) -> Result<(), String> {
        let first = self.profiles.find_name_of(&self.main_dir);
        let name = &profile.name;
        if profile.dir == self.main_dir {
            self.notice = Some(format!("The other accounts can use the setup of {name}."));
            return Ok(());
        }
        let is_shared = self.profiles.shares_setup(&profile.dir) != Some(true);
        self.profiles.set_shares_setup(&profile.dir, is_shared);
        self.notice = Some(match is_shared {
            true => format!(
                "{name} uses the Claude setup of {first} the next time you open it. Your logins stay apart."
            ),
            false => format!("{name} keeps what it has now and no longer follows {first}."),
        });
        self.save()
    }

    fn rename(&mut self, stage: &mut Stage, old: &str) -> Result<(), String> {
        let question = [format!(
            "A new name for {old}. Its login and chats stay the same."
        )];
        let Some(new) = ask_text(stage, "Rename", &question, old) else {
            return Ok(());
        };
        if let Err(problem) = self.profiles.rename(old, &new) {
            self.notice = Some(format!("{old} keeps its name, {problem}."));
            return Ok(());
        }
        self.save()
    }

    fn sign_in_to(&mut self, stage: &mut Stage, profile: &Profile) -> bool {
        let name = &profile.name;
        let lines = match sign_in(stage, self.launcher_dir, &profile.dir) {
            Err(problem) => vec![format!("{name} is not signed in, {problem}.")],
            Ok(login) => match self.find_same_login(&login, &profile.dir) {
                None => {
                    self.notice = Some(format!("{name} is signed in as {}.", login.email));
                    if let Err(problem) = self.settle(stage, profile) {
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
        if let Err(problem) = remember_choice(&profile.dir) {
            self.notice = Some(format!("{} did not open, {problem}.", profile.name));
            return None;
        }
        remember_leaving_at_limit(false);
        Some(ToolsEnd::Start(Outcome::InProfile {
            dir: profile.dir.clone(),
            next: None,
        }))
    }

    fn remove_account(&mut self, index: usize, profile: &Profile) -> Result<(), String> {
        if profile.dir == self.main_dir || profile.dir == self.active_dir {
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
    offer: Option<&SwitchOffer>,
) -> Result<ToolsEnd, String> {
    let main_dir =
        find_main_claude_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let mut page = AccountsPage {
        profiles: Profiles::load(&main_dir.join("launcher")),
        active_dir: launcher_dir.parent().unwrap_or(launcher_dir),
        main_dir,
        launcher_dir,
        logins: Vec::new(),
        notice: offer.map(SwitchOffer::explain),
    };
    page.look_up_logins(stage);
    let mut selected = offer
        .and_then(|offer| {
            let accounts = page.list_accounts();
            accounts
                .iter()
                .position(|(profile, _)| *profile == offer.to)
        })
        .unwrap_or(0);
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
                let rows = list_limit_rows(page.profiles.at_limit);
                if let Some(row) = rows.get(index - accounts.len() - 1) {
                    change_limit_row(stage, *row, &mut page.profiles);
                }
                page.save()?;
            }
            (ListEnd::Key('f', _), Some((profile, _))) => {
                if let Some(chat) = chat {
                    toggle_folder_rule(&mut page.profiles, chat, &profile.name);
                    page.save()?;
                }
            }
            (ListEnd::Key('m', _), Some(account)) => {
                page.set_main(account)?;
                selected = 0;
            }
            (ListEnd::Key('s', _), Some((profile, _))) => page.toggle_shared_setup(profile)?,
            (ListEnd::Key('r', _), Some((profile, _))) => page.rename(stage, &profile.name)?,
            (ListEnd::Key('l', _), Some((profile, _))) => {
                page.sign_in_to(stage, profile);
                page.look_up_logins(stage);
            }
            (ListEnd::Key(..), Some((profile, _))) => page.remove_account(selected, profile)?,
            (ListEnd::Key(..), None) => {}
        }
    }
}
