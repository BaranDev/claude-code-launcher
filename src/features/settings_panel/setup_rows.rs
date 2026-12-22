use std::path::PathBuf;

use crate::app::read_active_skin_name;
use crate::features::tab_status::change_tab_status;
use crate::settings::{Settings, TabStatus, describe_save_failure};
use crate::setup::ccl::{CclState, find_installed_exe, install_ccl, remove_ccl_alias};
use crate::setup::ccl_npm::{CclHome, remove_npm_ccl, write_npm_ccl};
use crate::setup::profile::{
    build_launch_expression, is_profile_on, remove_profile, write_profile,
};
use crate::skin::load_skin;

use crate::setup::env::SetupEnv;

const ROW_COUNT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupRow {
    Ccl,
    Profile,
    TabStatus,
    Animations,
    ChatSkin,
    ChatsPerPage,
    KeepChats,
    UsageLimits,
    NewView,
    ChatAlerts,
    Companion,
    Skin,
    AutoUpdate,
    CheckNow,
    WhatsNew,
    ReportIssue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowValue {
    Switch(bool),
    Tab(TabStatus),
    Locked,
    Choice(String),
    Button,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowSummary {
    pub value: RowValue,
    pub hints: Vec<String>,
    pub failure: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupChoices {
    pub ccl_on: bool,
    pub profile_on: bool,
    pub tab_status: TabStatus,
}

pub fn list_setup_rows(is_windows: bool) -> Vec<SetupRow> {
    [
        SetupRow::Ccl,
        SetupRow::Profile,
        SetupRow::TabStatus,
        SetupRow::Animations,
        SetupRow::Skin,
    ]
    .into_iter()
    .filter(|row| is_windows || *row != SetupRow::Profile)
    .collect()
}

pub fn find_row_name(row: SetupRow) -> &'static str {
    match row {
        SetupRow::Ccl => "ccl command",
        SetupRow::Profile => "Terminal profile",
        SetupRow::TabStatus => "Tab status",
        SetupRow::Animations => "Animations",
        SetupRow::ChatSkin => "Skin behind chats",
        SetupRow::ChatsPerPage => "Chats per page",
        SetupRow::KeepChats => "Keep chats for",
        SetupRow::UsageLimits => "Usage limits",
        SetupRow::NewView => "New view (experimental)",
        SetupRow::ChatAlerts => "Tell me when a chat needs me",
        SetupRow::Companion => "Companion",
        SetupRow::Skin => "Skin",
        SetupRow::AutoUpdate => "Update checks",
        SetupRow::CheckNow => "Check now",
        SetupRow::WhatsNew => "What's new",
        SetupRow::ReportIssue => "Report a bug or request a feature",
    }
}

pub fn list_default_hints(row: SetupRow) -> Vec<String> {
    let lines: &[&str] = match row {
        SetupRow::Ccl => &["type ccl in any terminal to open the launcher"],
        SetupRow::Profile => &["adds \"Claude Launcher\" to the Windows Terminal tab menu"],
        SetupRow::TabStatus => &[
            "ring and ! on the tab while Claude waits for you",
            "launcher chats · every Claude chat · off",
        ],
        SetupRow::Animations => &["intro, outro and the sun"],
        SetupRow::ChatSkin => &["the skin shows behind the chat"],
        SetupRow::KeepChats => &["Claude deletes chats you have not used for this long"],
        SetupRow::UsageLimits => &["your 5 hour and 7 day limits at the top"],
        SetupRow::NewView => &[
            "chats in tabs, side by side, undo, search and more",
            "off is the view with one chat at a time",
        ],
        SetupRow::ChatAlerts => &["a sound and a notification from chats in other tabs"],
        SetupRow::Companion => &["a small creature that shows what your chats are doing"],
        SetupRow::ChatsPerPage
        | SetupRow::Skin
        | SetupRow::CheckNow
        | SetupRow::WhatsNew
        | SetupRow::ReportIssue => &[],
        SetupRow::AutoUpdate => &["look for a new version when the launcher opens"],
    };
    lines.iter().map(ToString::to_string).collect()
}

fn cycle_tab_status(current: TabStatus, direction: Direction) -> TabStatus {
    match (current, direction) {
        (TabStatus::Launcher, Direction::Forward) | (TabStatus::Off, Direction::Backward) => {
            TabStatus::Everywhere
        }
        (TabStatus::Everywhere, Direction::Forward)
        | (TabStatus::Launcher, Direction::Backward) => TabStatus::Off,
        (TabStatus::Off, Direction::Forward) | (TabStatus::Everywhere, Direction::Backward) => {
            TabStatus::Launcher
        }
    }
}

pub struct SetupModel {
    pub env: SetupEnv,
    pub wanted: SetupChoices,
    pub actual: SetupChoices,
    pub has_new_view: bool,
    ccl_lock: Option<PathBuf>,
    ccl_home: CclHome,
    is_ccl_full_install: bool,
    failures: [Option<String>; ROW_COUNT],
    notes: [Option<String>; ROW_COUNT],
}

impl SetupModel {
    pub fn open(env: SetupEnv, settings: &Settings, is_first_run: bool) -> SetupModel {
        let state = env.read_ccl_state();
        let ccl_home = env.find_ccl_home(&state);
        let ccl_lock = match &state {
            CclState::Locked(path) => Some(path.clone()),
            CclState::On | CclState::Off | CclState::Npm(_) => None,
        };
        let actual = SetupChoices {
            ccl_on: matches!(state, CclState::On | CclState::Npm(_)),
            profile_on: env.is_windows && is_profile_on(&env.find_local_app_data()),
            tab_status: settings.tab_status,
        };
        let mut model = SetupModel {
            env,
            wanted: actual.clone(),
            actual,
            has_new_view: settings.new_view,
            ccl_lock,
            is_ccl_full_install: ccl_home == CclHome::Full,
            ccl_home,
            failures: Default::default(),
            notes: Default::default(),
        };
        if is_first_run {
            model.choose_first_run_defaults();
        }
        model
    }

    fn choose_first_run_defaults(&mut self) {
        self.wanted.ccl_on |= self.ccl_lock.is_none();
        let has_launch_target = self.wanted.ccl_on || self.env.find_hook_exe().is_some();
        self.wanted.profile_on |= self.env.is_windows && has_launch_target;
    }

    pub fn find_row_label(&self, row: SetupRow) -> &'static str {
        match (row, self.is_ccl_full_install) {
            (SetupRow::Ccl, true) => "ccl and claude-launcher commands",
            _ => find_row_name(row),
        }
    }

    pub fn list_panel_rows(&self) -> Vec<SetupRow> {
        list_setup_rows(self.env.is_windows)
            .into_iter()
            .filter(|row| *row != SetupRow::Skin)
            .flat_map(|row| match row {
                SetupRow::Animations => vec![
                    row,
                    SetupRow::ChatSkin,
                    SetupRow::ChatsPerPage,
                    SetupRow::KeepChats,
                    SetupRow::UsageLimits,
                    SetupRow::NewView,
                    SetupRow::ChatAlerts,
                    SetupRow::Companion,
                ],
                _ => vec![row],
            })
            .filter(|row| {
                self.has_new_view || !matches!(row, SetupRow::ChatAlerts | SetupRow::Companion)
            })
            .chain([
                SetupRow::AutoUpdate,
                SetupRow::CheckNow,
                SetupRow::WhatsNew,
                SetupRow::ReportIssue,
            ])
            .collect()
    }

    pub fn change_row(&mut self, row: SetupRow, direction: Direction) -> bool {
        match row {
            SetupRow::Ccl => self.toggle_ccl(),
            SetupRow::Profile => self.toggle_profile(),
            SetupRow::TabStatus => {
                self.wanted.tab_status = cycle_tab_status(self.wanted.tab_status, direction);
                true
            }
            SetupRow::Animations
            | SetupRow::ChatSkin
            | SetupRow::ChatsPerPage
            | SetupRow::KeepChats
            | SetupRow::UsageLimits
            | SetupRow::NewView
            | SetupRow::ChatAlerts
            | SetupRow::Companion
            | SetupRow::Skin
            | SetupRow::AutoUpdate
            | SetupRow::CheckNow
            | SetupRow::WhatsNew
            | SetupRow::ReportIssue => false,
        }
    }

    fn toggle_ccl(&mut self) -> bool {
        if self.ccl_lock.is_some() {
            return false;
        }
        self.wanted.ccl_on = !self.wanted.ccl_on;
        self.wanted.profile_on &= self.wanted.ccl_on;
        true
    }

    fn toggle_profile(&mut self) -> bool {
        self.wanted.profile_on = !self.wanted.profile_on;
        self.wanted.ccl_on |= self.wanted.profile_on && self.ccl_lock.is_none();
        true
    }

    pub fn describe_row(&self, row: SetupRow) -> RowSummary {
        let index = row as usize;
        RowSummary {
            value: self.read_value(row),
            hints: self.list_hints(row),
            failure: self.failures[index].clone(),
        }
    }

    fn read_value(&self, row: SetupRow) -> RowValue {
        match row {
            SetupRow::Ccl if self.ccl_lock.is_some() => RowValue::Locked,
            SetupRow::Ccl => RowValue::Switch(self.wanted.ccl_on),
            SetupRow::Profile => RowValue::Switch(self.wanted.profile_on),
            SetupRow::TabStatus => RowValue::Tab(self.wanted.tab_status),
            SetupRow::CheckNow | SetupRow::WhatsNew | SetupRow::ReportIssue => RowValue::Button,
            SetupRow::Animations
            | SetupRow::ChatSkin
            | SetupRow::ChatsPerPage
            | SetupRow::KeepChats
            | SetupRow::UsageLimits
            | SetupRow::NewView
            | SetupRow::ChatAlerts
            | SetupRow::Companion
            | SetupRow::Skin
            | SetupRow::AutoUpdate => RowValue::Switch(false),
        }
    }

    fn list_hints(&self, row: SetupRow) -> Vec<String> {
        if let Some(note) = &self.notes[row as usize] {
            return vec![note.clone()];
        }
        match (row, &self.ccl_lock) {
            (SetupRow::Ccl, Some(path)) => vec![
                "another ccl is already on your PATH:".to_string(),
                crate::text::keep_path_end(&path.display().to_string(), 56),
            ],
            (SetupRow::Ccl, None) if self.needs_path_entry() => {
                vec!["add ~/.local/bin to your PATH".to_string()]
            }
            _ => list_default_hints(row),
        }
    }

    fn needs_path_entry(&self) -> bool {
        let is_unix_install = !self.env.is_windows && self.wanted.ccl_on;
        is_unix_install && !self.env.is_install_dir_on_path()
    }

    pub fn apply_changes(&mut self, settings: &mut Settings) -> bool {
        self.failures = Default::default();
        let is_ccl_ok = self.apply_ccl_change(settings);
        self.apply_profile_change(is_ccl_ok);
        self.apply_tab_status_change(settings);
        self.failures.iter().all(Option::is_none)
    }

    pub fn revert_failed_rows(&mut self) {
        if self.failures[SetupRow::Ccl as usize].is_some() {
            self.wanted.ccl_on = self.actual.ccl_on;
        }
        if self.failures[SetupRow::Profile as usize].is_some() {
            self.wanted.profile_on = self.actual.profile_on;
        }
        if self.failures[SetupRow::TabStatus as usize].is_some() {
            self.wanted.tab_status = self.actual.tab_status;
        }
    }

    fn record_result(&mut self, row: SetupRow, result: Result<(), String>) -> bool {
        let failure = result.err();
        let is_ok = failure.is_none();
        self.failures[row as usize] = failure;
        is_ok
    }

    fn apply_ccl_change(&mut self, settings: &mut Settings) -> bool {
        if self.wanted.ccl_on == self.actual.ccl_on {
            return true;
        }
        let result = match self.wanted.ccl_on {
            true => self.turn_ccl_on(),
            false => self.turn_ccl_off(),
        }
        .and_then(|()| self.remember_ccl_choice(settings));
        let is_ok = self.record_result(SetupRow::Ccl, result);
        if is_ok && !self.actual.ccl_on {
            let repointed = self.repoint_global_hooks(settings);
            self.failures[SetupRow::TabStatus as usize] = repointed.err();
        }
        is_ok
    }

    fn repoint_global_hooks(&mut self, settings: &mut Settings) -> Result<(), String> {
        if self.actual.tab_status != TabStatus::Everywhere {
            return Ok(());
        }
        let (launcher_dir, claude_dir) = (&self.env.launcher_dir, &self.env.claude_dir);
        if let Some(exe) = self.env.find_hook_exe() {
            return change_tab_status(
                settings,
                TabStatus::Everywhere,
                launcher_dir,
                claude_dir,
                &exe,
            );
        }
        let exe = self
            .env
            .current_exe
            .as_deref()
            .ok_or_else(|| "could not find the launcher program".to_string())?;
        let fallback = match self.wanted.tab_status {
            TabStatus::Off => TabStatus::Off,
            TabStatus::Launcher | TabStatus::Everywhere => TabStatus::Launcher,
        };
        change_tab_status(settings, fallback, launcher_dir, claude_dir, exe)?;
        self.actual.tab_status = fallback;
        self.wanted.tab_status = fallback;
        if fallback == TabStatus::Launcher {
            self.notes[SetupRow::TabStatus as usize] =
                Some("switched to launcher chats because the ccl command is off".to_string());
        }
        settings
            .save(launcher_dir)
            .map_err(|error| describe_save_failure(launcher_dir, &error))
    }

    fn remember_ccl_choice(&self, settings: &mut Settings) -> Result<(), String> {
        settings.ccl_wanted = self.wanted.ccl_on;
        let launcher_dir = &self.env.launcher_dir;
        settings
            .save(launcher_dir)
            .map_err(|error| describe_save_failure(launcher_dir, &error))
    }

    fn install_ccl_copies(&mut self) -> Result<(), String> {
        let install_dir = self.env.find_install_dir();
        let exe = find_installed_exe(&install_dir, self.env.is_windows)
            .or_else(|| self.env.current_exe.clone())
            .ok_or_else(|| "could not find the launcher program".to_string())?;
        install_ccl(
            &install_dir,
            &exe,
            self.env.is_windows,
            &*self.env.add_to_path,
        )?;
        self.ccl_home = CclHome::Alias;
        Ok(())
    }

    fn turn_ccl_on(&mut self) -> Result<(), String> {
        match self.ccl_home.clone() {
            CclHome::Npm(bin_dir) => write_npm_ccl(&bin_dir, self.env.is_windows)?,
            CclHome::Alias | CclHome::Full => self.install_ccl_copies()?,
        }
        self.actual.ccl_on = true;
        Ok(())
    }

    fn turn_ccl_off(&mut self) -> Result<(), String> {
        match &self.ccl_home {
            CclHome::Npm(bin_dir) => remove_npm_ccl(bin_dir)?,
            CclHome::Alias | CclHome::Full => {
                remove_ccl_alias(&self.env.find_install_dir(), self.env.is_windows)?
            }
        }
        self.actual.ccl_on = false;
        Ok(())
    }

    fn apply_profile_change(&mut self, is_ccl_ok: bool) {
        if self.wanted.profile_on == self.actual.profile_on {
            return;
        }
        let result = match (is_ccl_ok, self.wanted.profile_on) {
            (false, _) => Err("not changed because the ccl command change failed".to_string()),
            (true, true) => self.turn_profile_on(),
            (true, false) => self.turn_profile_off(),
        };
        self.record_result(SetupRow::Profile, result);
    }

    fn build_profile_launch(&self) -> Result<String, String> {
        let needs_command = "the ccl command is needed for the Terminal profile".to_string();
        self.env
            .find_hook_exe()
            .map(|exe| build_launch_expression(&exe))
            .ok_or(needs_command)
    }

    fn turn_profile_on(&mut self) -> Result<(), String> {
        let launch = self.build_profile_launch()?;
        let shell = self
            .env
            .find_shell()
            .ok_or_else(|| "PowerShell was not found on your PATH".to_string())?;
        let assets_dir = self.env.launcher_dir.join("assets");
        let (skin, _) = load_skin(
            &read_active_skin_name(&self.env.launcher_dir),
            &self.env.launcher_dir,
        );
        let warnings = write_profile(
            &self.env.find_local_app_data(),
            &assets_dir,
            &shell,
            &launch,
            &skin,
        )?;
        self.actual.profile_on = true;
        let restart = "restart Windows Terminal to see it".to_string();
        self.notes[SetupRow::Profile as usize] = Some(
            warnings
                .into_iter()
                .chain([restart])
                .collect::<Vec<_>>()
                .join("; "),
        );
        Ok(())
    }

    fn turn_profile_off(&mut self) -> Result<(), String> {
        remove_profile(&self.env.find_local_app_data())?;
        self.actual.profile_on = false;
        self.notes[SetupRow::Profile as usize] = None;
        Ok(())
    }

    fn apply_tab_status_change(&mut self, settings: &mut Settings) {
        if self.wanted.tab_status == self.actual.tab_status {
            return;
        }
        let result = self.change_tab_status_now(settings);
        self.record_result(SetupRow::TabStatus, result);
    }

    fn find_hook_exe_for(&mut self, choice: TabStatus) -> Result<PathBuf, String> {
        if let Some(exe) = self.env.find_hook_exe() {
            return Ok(exe);
        }
        if choice != TabStatus::Everywhere {
            return self
                .env
                .current_exe
                .clone()
                .ok_or_else(|| "could not find the launcher program".to_string());
        }
        self.turn_ccl_on_for_hooks()?;
        self.env
            .find_hook_exe()
            .ok_or_else(|| "tab status for every chat needs the ccl command on".to_string())
    }

    fn turn_ccl_on_for_hooks(&mut self) -> Result<(), String> {
        if self.ccl_lock.is_some() {
            return Err("tab status for every chat needs the ccl command on".to_string());
        }
        self.turn_ccl_on()?;
        self.wanted.ccl_on = true;
        Ok(())
    }

    fn change_tab_status_now(&mut self, settings: &mut Settings) -> Result<(), String> {
        let choice = self.wanted.tab_status;
        let exe = self.find_hook_exe_for(choice)?;
        let (launcher_dir, claude_dir) = (&self.env.launcher_dir, &self.env.claude_dir);
        change_tab_status(settings, choice, launcher_dir, claude_dir, &exe)?;
        self.actual.tab_status = choice;
        settings
            .save(launcher_dir)
            .map_err(|error| describe_save_failure(launcher_dir, &error))
    }
}
