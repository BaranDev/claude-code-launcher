use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::features::tab_status::choose_hook_exe;
use crate::features::tab_status::dev_build::find_exe_to_keep;
use crate::launch::{find_on_path, find_own_exe};
use crate::setup::ccl::{CclState, find_install_dir, find_installed_exe, read_ccl_state};
use crate::setup::ccl_npm::{CclHome, find_ccl_home, find_npm_bin_dir};
use crate::setup::update::{InstallKind, classify_install};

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

pub fn drop_npx_folders(search_path: &OsStr) -> OsString {
    let kept = std::env::split_paths(search_path)
        .filter(|folder| !folder.iter().any(|part| part == "_npx"));
    std::env::join_paths(kept).unwrap_or_else(|_| search_path.to_os_string())
}

impl SetupEnv {
    pub fn detect(launcher_dir: &Path) -> SetupEnv {
        let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
        let home = crate::app::find_home_dir()
            .unwrap_or_else(|| claude_dir.parent().unwrap_or(claude_dir).to_path_buf());
        SetupEnv {
            is_windows: cfg!(windows),
            home,
            local_app_data: std::env::var_os("LOCALAPPDATA")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            search_path: drop_npx_folders(&std::env::var_os("PATH").unwrap_or_default()),
            launcher_dir: launcher_dir.to_path_buf(),
            claude_dir: claude_dir.to_path_buf(),
            current_exe: find_own_exe().ok(),
            add_to_path: Box::new(add_to_system_path),
        }
    }

    pub fn find_ccl_home(&self, state: &CclState) -> CclHome {
        let install_dir = self.find_install_dir();
        find_ccl_home(state, &install_dir, &self.search_path, self.is_windows)
    }

    pub fn find_install_dir(&self) -> PathBuf {
        find_install_dir(self.is_windows, &self.home, self.local_app_data.as_deref())
    }

    pub fn find_hook_exe(&self) -> Option<PathBuf> {
        let current_exe = self.current_exe.as_ref()?;
        let installed = find_installed_exe(&self.find_install_dir(), self.is_windows)
            .or_else(|| find_exe_to_keep(current_exe, &self.launcher_dir, &self.claude_dir));
        choose_hook_exe(installed, current_exe)
    }

    pub fn find_starter(&self, exe: &Path) -> PathBuf {
        if classify_install(exe, &self.find_install_dir()) != InstallKind::Npm {
            return exe.to_path_buf();
        }
        let name = match self.is_windows {
            true => "claude-launcher.cmd",
            false => "claude-launcher",
        };
        find_npm_bin_dir(&CclState::Off, &self.search_path, self.is_windows)
            .map_or_else(|| exe.to_path_buf(), |folder| folder.join(name))
    }

    pub fn read_ccl_state(&self) -> CclState {
        read_ccl_state(&self.find_install_dir(), &self.search_path, self.is_windows)
    }

    pub fn find_local_app_data(&self) -> PathBuf {
        match &self.local_app_data {
            Some(path) => path.clone(),
            None => self.home.join("AppData").join("Local"),
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_npm_copy_is_started_through_npm_so_updates_work() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("npm");
        let modules = bin.join("node_modules/@barandev/claude-launcher");
        fs::create_dir_all(&modules).unwrap();
        fs::write(
            bin.join("claude-launcher.cmd"),
            "node @barandev\\claude-launcher",
        )
        .unwrap();
        let env = SetupEnv {
            is_windows: true,
            search_path: bin.clone().into_os_string(),
            local_app_data: Some(home.path().join("local")),
            ..SetupEnv::detect(&home.path().join("launcher"))
        };
        let exe = modules.join("claude-launcher.exe");
        assert_eq!(env.find_starter(&exe), bin.join("claude-launcher.cmd"));
        let own = home.path().join("tools").join("claude-launcher.exe");
        assert_eq!(env.find_starter(&own), own);
        let hidden = SetupEnv {
            search_path: OsString::new(),
            ..env
        };
        assert_eq!(hidden.find_starter(&exe), exe);
    }
}
