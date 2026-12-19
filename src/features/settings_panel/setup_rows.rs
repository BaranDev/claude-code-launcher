use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::features::tab_status::{change_tab_status, choose_hook_exe};
use crate::launch::find_on_path;
use crate::settings::{Settings, TabStatus, describe_save_failure};
use crate::setup::ccl::{
    CclState, find_install_dir, find_installed_exe, install_ccl, read_ccl_state, remove_ccl,
};
use crate::setup::profile::{
    build_launch_expression, is_profile_on, remove_profile, write_profile,
};

const ROW_COUNT: usize = 5;

type AddToPath = Box<dyn Fn(&Path) -> Result<(), String>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupRow {
    Ccl,
    Profile,
    TabStatus,
    Animations,
    Skin,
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

pub struct SetupEnv {
    pub is_windows: bool,
    pub home: PathBuf,
    pub local_app_data: Option<PathBuf>,
    pub search_path: OsString,
    pub launcher_dir: PathBuf,
    pub claude_dir: PathBuf,
    pub current_exe: Option<PathBuf>,
    pub add_to_path: AddToPath,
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
        SetupRow::Skin => "Skin",
    }
}

pub fn list_default_hints(row: SetupRow) -> Vec<String> {
    let lines: &[&str] = match row {
        SetupRow::Ccl => &["type ccl in any terminal to open the launcher"],
        SetupRow::Profile => &["adds \"Claude\" to the Windows Terminal tab menu"],
        SetupRow::TabStatus => &[
            "ring and ! on the tab while Claude waits for you",
            "launcher chats · every Claude chat · off",
        ],
        SetupRow::Animations => &["intro, outro and the sun"],
        SetupRow::Skin => &[],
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

#[cfg(windows)]
fn add_to_system_path(dir: &Path) -> Result<(), String> {
    crate::setup::path_env::add_to_user_path(dir)
}

#[cfg(not(windows))]
fn add_to_system_path(_dir: &Path) -> Result<(), String> {
    Ok(())
}

impl SetupEnv {
    pub fn detect(launcher_dir: &Path) -> SetupEnv {
        let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
        let home = claude_dir.parent().unwrap_or(claude_dir);
        SetupEnv {
            is_windows: cfg!(windows),
            home: home.to_path_buf(),
            local_app_data: std::env::var_os("LOCALAPPDATA")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            search_path: std::env::var_os("PATH").unwrap_or_default(),
            launcher_dir: launcher_dir.to_path_buf(),
            claude_dir: claude_dir.to_path_buf(),
            current_exe: std::env::current_exe().ok(),
            add_to_path: Box::new(add_to_system_path),
        }
    }

    pub fn find_install_dir(&self) -> PathBuf {
        find_install_dir(self.is_windows, &self.home, self.local_app_data.as_deref())
    }

    pub fn find_hook_exe(&self) -> Option<PathBuf> {
        let installed = find_installed_exe(&self.find_install_dir(), self.is_windows);
        choose_hook_exe(installed, self.current_exe.as_ref()?)
    }

    fn find_local_app_data(&self) -> PathBuf {
        match &self.local_app_data {
            Some(path) => path.clone(),
            None => self.home.join("AppData").join("Local"),
        }
    }

    fn find_launcher_name(&self) -> &'static str {
        match self.is_windows {
            true => "claude-launcher.exe",
            false => "claude-launcher",
        }
    }

    fn is_launcher_on_path(&self) -> bool {
        let names = [self.find_launcher_name()];
        find_on_path(&self.search_path, &names, &|path| path.is_file()).is_some()
    }

    fn is_install_dir_on_path(&self) -> bool {
        let install_dir = self.find_install_dir();
        std::env::split_paths(&self.search_path).any(|entry| entry == install_dir)
    }

    fn find_shell(&self) -> Option<PathBuf> {
        ["pwsh.exe", "powershell.exe"]
            .into_iter()
            .find_map(|name| find_on_path(&self.search_path, &[name], &|path| path.is_file()))
    }
}

pub struct SetupModel {
    pub env: SetupEnv,
    pub wanted: SetupChoices,
    pub actual: SetupChoices,
    ccl_lock: Option<PathBuf>,
    failures: [Option<String>; ROW_COUNT],
    notes: [Option<String>; ROW_COUNT],
}

impl SetupModel {
    pub fn open(env: SetupEnv, settings: &Settings, is_first_run: bool) -> SetupModel {
        let state = read_ccl_state(&env.find_install_dir(), &env.search_path, env.is_windows);
        let ccl_lock = match &state {
            CclState::Locked(path) => Some(path.clone()),
            CclState::On | CclState::Off => None,
        };
        let actual = SetupChoices {
            ccl_on: state == CclState::On,
            profile_on: env.is_windows && is_profile_on(&env.find_local_app_data()),
            tab_status: settings.tab_status,
        };
        let mut model = SetupModel {
            env,
            wanted: actual.clone(),
            actual,
            ccl_lock,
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
        let can_use_profile = self.ccl_lock.is_none() || self.env.is_launcher_on_path();
        self.wanted.profile_on |= self.env.is_windows && can_use_profile;
    }

    pub fn list_panel_rows(&self) -> Vec<SetupRow> {
        list_setup_rows(self.env.is_windows)
            .into_iter()
            .filter(|row| *row != SetupRow::Skin)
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
            SetupRow::Animations | SetupRow::Skin => false,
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
            SetupRow::Animations | SetupRow::Skin => RowValue::Switch(false),
        }
    }

    fn list_hints(&self, row: SetupRow) -> Vec<String> {
        if let Some(note) = &self.notes[row as usize] {
            return vec![note.clone()];
        }
        match (row, &self.ccl_lock) {
            (SetupRow::Ccl, Some(path)) => {
                vec![format!("another ccl is already at {}", path.display())]
            }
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
        let pending = self.list_pending_rows();
        for row in &pending {
            self.failures[*row as usize] = None;
        }
        let is_ccl_ok = self.apply_ccl_change(settings);
        self.apply_profile_change(is_ccl_ok);
        self.apply_tab_status_change(settings);
        pending
            .iter()
            .all(|row| self.failures[*row as usize].is_none())
    }

    fn list_pending_rows(&self) -> Vec<SetupRow> {
        [
            (SetupRow::Ccl, self.wanted.ccl_on != self.actual.ccl_on),
            (
                SetupRow::Profile,
                self.wanted.profile_on != self.actual.profile_on,
            ),
            (
                SetupRow::TabStatus,
                self.wanted.tab_status != self.actual.tab_status,
            ),
        ]
        .into_iter()
        .filter_map(|(row, is_pending)| is_pending.then_some(row))
        .collect()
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
        };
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
        change_tab_status(settings, TabStatus::Launcher, launcher_dir, claude_dir, exe)?;
        self.actual.tab_status = TabStatus::Launcher;
        self.wanted.tab_status = TabStatus::Launcher;
        self.notes[SetupRow::TabStatus as usize] =
            Some("switched to launcher chats because the ccl command is off".to_string());
        settings
            .save(launcher_dir)
            .map_err(|error| describe_save_failure(launcher_dir, &error))
    }

    fn turn_ccl_on(&mut self) -> Result<(), String> {
        let exe = self
            .env
            .current_exe
            .as_deref()
            .ok_or_else(|| "could not find the launcher program".to_string())?;
        let install_dir = self.env.find_install_dir();
        install_ccl(
            &install_dir,
            exe,
            self.env.is_windows,
            &*self.env.add_to_path,
        )?;
        self.actual.ccl_on = true;
        Ok(())
    }

    fn turn_ccl_off(&mut self) -> Result<(), String> {
        remove_ccl(&self.env.find_install_dir(), self.env.is_windows)?;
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
        if self.ccl_lock.is_some() {
            return match self.env.is_launcher_on_path() {
                true => Ok(build_launch_expression(None)),
                false => Err(needs_command),
            };
        }
        find_installed_exe(&self.env.find_install_dir(), self.env.is_windows)
            .map(|exe| build_launch_expression(Some(&exe)))
            .ok_or(needs_command)
    }

    fn turn_profile_on(&mut self) -> Result<(), String> {
        let launch = self.build_profile_launch()?;
        let shell = self
            .env
            .find_shell()
            .ok_or_else(|| "PowerShell was not found on your PATH".to_string())?;
        let assets_dir = self.env.launcher_dir.join("assets");
        write_profile(
            &self.env.find_local_app_data(),
            &assets_dir,
            &shell,
            &launch,
        )?;
        self.actual.profile_on = true;
        self.notes[SetupRow::Profile as usize] =
            Some("restart Windows Terminal to see it".to_string());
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
