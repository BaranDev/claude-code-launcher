use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::chats::trash::list_trashed_chats;
use crate::features::tab_status::global::{has_launcher_changes, remove_global_hooks};
use crate::setup::aside::{is_present, list_aside_copies};
use crate::setup::ccl_npm::{find_npm_bin_dir, is_written_shim, list_shim_names};
use crate::setup::profile::{find_fragment_path, remove_profile};
use crate::skills::search_chats::{find_search_skill, remove_search_skill};
use crate::skin::skill::{
    SkillState, find_skill_dir, list_our_skill_folders, read_skill_state, remove_skill,
};

pub struct Targets {
    pub is_windows: bool,
    pub claude_dir: PathBuf,
    pub launcher_dir: PathBuf,
    pub install_dir: PathBuf,
    pub local_app_data: PathBuf,
    pub should_remove_title_env: bool,
    pub has_path_entry: bool,
    pub npm_bin_dir: Option<PathBuf>,
}

pub struct Removal {
    pub busy: Vec<PathBuf>,
    pub errors: Vec<String>,
}

fn is_our_ccl_link(path: &Path) -> bool {
    fs::read_link(path).is_ok_and(|target| target == Path::new("claude-launcher"))
}

fn list_install_names(is_windows: bool) -> &'static [&'static str] {
    match is_windows {
        true => &["claude-launcher.exe", "ccl.exe"],
        false => &["claude-launcher", "ccl"],
    }
}

fn is_ours(path: &Path, is_windows: bool) -> bool {
    let is_unix_link = !is_windows && path.file_name() == Some("ccl".as_ref());
    match is_unix_link {
        true => is_our_ccl_link(path),
        false => is_present(path),
    }
}

fn remove_file_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn remove_dir_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn should_reset_entry(name: &OsStr, should_keep_skins: bool) -> bool {
    let is_kept_skins = should_keep_skins && name == "skins";
    let kept_names = ["assets", "trash", "undo", "backup", "profiles.toml"];
    !is_kept_skins && !kept_names.iter().any(|kept| name == *kept)
}

fn describe_failure(path: &Path, error: io::Error) -> String {
    format!("could not remove {}: {error}", path.display())
}

impl Targets {
    fn find_settings_side_files(&self) -> [PathBuf; 2] {
        [
            self.claude_dir.join("settings.json.launcher-backup"),
            self.claude_dir.join("settings.json.launcher-tmp"),
        ]
    }

    fn find_fragment(&self) -> PathBuf {
        find_fragment_path(&self.local_app_data)
    }

    pub fn list_install_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = list_install_names(self.is_windows)
            .iter()
            .map(|name| self.install_dir.join(name))
            .filter(|path| is_ours(path, self.is_windows))
            .collect();
        files.extend(self.list_aside_files());
        let shims: Vec<PathBuf> = self
            .list_npm_shims()
            .into_iter()
            .filter(|path| !files.contains(path))
            .collect();
        files.extend(shims);
        files
    }

    fn list_aside_files(&self) -> Vec<PathBuf> {
        match self.is_windows {
            true => list_install_names(true)
                .iter()
                .flat_map(|name| list_aside_copies(&self.install_dir.join(name)))
                .collect(),
            false => Vec::new(),
        }
    }

    fn list_npm_shims(&self) -> Vec<PathBuf> {
        let Some(bin_dir) = &self.npm_bin_dir else {
            return Vec::new();
        };
        list_shim_names()
            .iter()
            .map(|name| bin_dir.join(name))
            .filter(|path| is_written_shim(path))
            .collect()
    }

    fn has_hooks(&self) -> bool {
        has_launcher_changes(&self.claude_dir, self.should_remove_title_env)
    }

    pub fn list_leftovers(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.has_hooks() {
            let settings = self.claude_dir.join("settings.json");
            lines.push(format!("tab status hooks in {}", settings.display()));
        }
        let side_files = self.find_settings_side_files();
        let present_side_files = side_files.iter().filter(|path| is_present(path));
        lines.extend(present_side_files.map(|path| path.display().to_string()));
        if is_present(&self.launcher_dir) {
            let folder = self.launcher_dir.display();
            lines.push(format!("{folder} (settings, skins, cache)"));
        }
        let undo_dir = self.launcher_dir.join("undo");
        if fs::read_dir(&undo_dir).is_ok_and(|mut entries| entries.next().is_some()) {
            lines.push("the copies that Undo file changes keeps".to_string());
        }
        match list_trashed_chats(&self.launcher_dir).len() {
            0 => {}
            1 => lines.push("1 deleted chat you could still bring back".to_string()),
            count => lines.push(format!("{count} deleted chats you could still bring back")),
        }
        let mut skill_folders = list_our_skill_folders(&self.claude_dir);
        skill_folders.extend(find_search_skill(&self.claude_dir));
        let skills = skill_folders.iter();
        lines.extend(skills.map(|folder| format!("skill in {}", folder.display())));
        if is_present(&self.find_fragment()) {
            let fragment = self.find_fragment();
            lines.push(format!("Windows Terminal profile {}", fragment.display()));
        }
        let install_files = self.list_install_files().into_iter();
        lines.extend(install_files.map(|path| path.display().to_string()));
        if self.has_path_entry {
            lines.push(format!("PATH entry {}", self.install_dir.display()));
        }
        lines
    }

    fn remove_install_files(&self, removal: &mut Removal) {
        for path in self.list_install_files() {
            match (remove_file_if_present(&path), self.is_windows) {
                (Ok(()), _) => {}
                (Err(_), true) => removal.busy.push(path),
                (Err(error), false) => removal.errors.push(describe_failure(&path, error)),
            }
        }
        if self.is_windows {
            let _ = fs::remove_dir(&self.install_dir);
        }
    }

    fn remove_settings_changes(&self, errors: &mut Vec<String>) {
        if self.has_hooks() {
            let removed = remove_global_hooks(&self.claude_dir, self.should_remove_title_env);
            errors.extend(removed.err());
        }
        for path in self.find_settings_side_files() {
            let removed = remove_file_if_present(&path);
            errors.extend(removed.err().map(|error| describe_failure(&path, error)));
        }
    }

    pub fn describe_user_skill(&self) -> Option<String> {
        let is_theirs = read_skill_state(&self.claude_dir) == SkillState::Theirs;
        let folder = find_skill_dir(&self.claude_dir);
        is_theirs.then(|| format!("{} is not ours, so it stays.", folder.display()))
    }

    pub fn has_skins(&self) -> bool {
        fs::read_dir(self.launcher_dir.join("skins"))
            .is_ok_and(|mut entries| entries.next().is_some())
    }

    pub fn reset_launcher(&self, should_keep_skins: bool) -> Vec<String> {
        let mut errors = Vec::new();
        self.remove_settings_changes(&mut errors);
        errors.extend(remove_skill(&self.claude_dir).err());
        errors.extend(remove_search_skill(&self.claude_dir).err());
        let Ok(entries) = fs::read_dir(&self.launcher_dir) else {
            return errors;
        };
        let entries_to_remove = entries
            .flatten()
            .filter(|entry| should_reset_entry(&entry.file_name(), should_keep_skins));
        for entry in entries_to_remove {
            let path = entry.path();
            let removed = match entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                true => remove_dir_if_present(&path),
                false => remove_file_if_present(&path),
            };
            errors.extend(removed.err().map(|error| describe_failure(&path, error)));
        }
        errors
    }

    pub fn remove_leftovers(&self, remove_path: &dyn Fn(&Path) -> Result<(), String>) -> Removal {
        let mut removal = Removal {
            busy: Vec::new(),
            errors: Vec::new(),
        };
        self.remove_settings_changes(&mut removal.errors);
        removal.errors.extend(remove_skill(&self.claude_dir).err());
        removal
            .errors
            .extend(remove_search_skill(&self.claude_dir).err());
        let removed = remove_dir_if_present(&self.launcher_dir);
        let failure = removed
            .err()
            .map(|error| describe_failure(&self.launcher_dir, error));
        removal.errors.extend(failure);
        removal
            .errors
            .extend(remove_profile(&self.local_app_data).err());
        self.remove_install_files(&mut removal);
        if self.has_path_entry {
            removal.errors.extend(remove_path(&self.install_dir).err());
        }
        removal
    }
}

fn quote_for_powershell(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

pub fn build_cleanup_script(pid: u32, busy: &[PathBuf], install_dir: &Path) -> String {
    let files: Vec<String> = busy.iter().map(|path| quote_for_powershell(path)).collect();
    format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500; Remove-Item -LiteralPath {} -Force -ErrorAction SilentlyContinue; try {{ [IO.Directory]::Delete({}) }} catch {{}}",
        files.join(","),
        quote_for_powershell(install_dir)
    )
}

#[cfg(windows)]
pub fn schedule_cleanup(busy: &[PathBuf], install_dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let script = build_cleanup_script(std::process::id(), busy, install_dir);
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("could not start the cleanup: {error}"))
}

#[cfg(not(windows))]
pub fn schedule_cleanup(_busy: &[PathBuf], _install_dir: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn is_in_user_path(dir: &Path) -> bool {
    crate::setup::path_env::is_in_registry_path("Environment", dir)
}

#[cfg(not(windows))]
fn is_in_user_path(_dir: &Path) -> bool {
    false
}

#[cfg(windows)]
pub fn remove_from_user_path(dir: &Path) -> Result<(), String> {
    crate::setup::path_env::remove_from_user_path(dir)
}

#[cfg(not(windows))]
pub fn remove_from_user_path(_dir: &Path) -> Result<(), String> {
    Ok(())
}

impl Targets {
    pub fn detect(launcher_dir: &Path) -> Targets {
        let env = crate::setup::env::SetupEnv::detect(launcher_dir);
        let settings = crate::settings::Settings::load(&env.launcher_dir, &env.claude_dir);
        let install_dir = env.find_install_dir();
        let npm_bin_dir = find_npm_bin_dir(&env.read_ccl_state(), &env.search_path, env.is_windows);
        Targets {
            npm_bin_dir,
            is_windows: env.is_windows,
            has_path_entry: env.is_windows && is_in_user_path(&install_dir),
            local_app_data: env.find_local_app_data(),
            should_remove_title_env: settings.added_title_env,
            claude_dir: env.claude_dir,
            launcher_dir: env.launcher_dir,
            install_dir,
        }
    }
}
