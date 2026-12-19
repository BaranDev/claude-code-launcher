use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::features::tab_status::choose_hook_exe;
use crate::launch::find_on_path;
use crate::setup::ccl::{find_install_dir, find_installed_exe};

type AddToPath = Box<dyn Fn(&Path) -> Result<(), String>>;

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

    pub fn find_local_app_data(&self) -> PathBuf {
        match &self.local_app_data {
            Some(path) => path.clone(),
            None => self.home.join("AppData").join("Local"),
        }
    }

    pub fn find_launcher_name(&self) -> &'static str {
        match self.is_windows {
            true => "claude-launcher.exe",
            false => "claude-launcher",
        }
    }

    pub fn is_launcher_on_path(&self) -> bool {
        let names = [self.find_launcher_name()];
        find_on_path(&self.search_path, &names, &|path| path.is_file()).is_some()
    }

    pub fn is_install_dir_on_path(&self) -> bool {
        let install_dir = self.find_install_dir();
        std::env::split_paths(&self.search_path).any(|entry| entry == install_dir)
    }

    pub fn find_shell(&self) -> Option<PathBuf> {
        ["pwsh.exe", "powershell.exe"]
            .into_iter()
            .find_map(|name| find_on_path(&self.search_path, &[name], &|path| path.is_file()))
    }
}
