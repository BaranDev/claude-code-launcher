use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use crate::launch::find_on_path;
use crate::log::log_event;
use crate::setup::update::{InstallKind, build_installer_command, is_newer};

#[derive(Clone, Debug)]
pub struct InstallPlan {
    pub kind: InstallKind,
    pub exe: PathBuf,
    pub latest: String,
    pub launcher_dir: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestartOffer {
    #[default]
    Open,
    Blocked,
    Later,
}

#[derive(Default)]
pub struct BackgroundInstall {
    running: Option<(String, Receiver<Result<(), String>>)>,
    ready: Option<String>,
    pub offer: RestartOffer,
}

impl BackgroundInstall {
    pub fn start(&mut self, plan: InstallPlan) {
        if self.running.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.running = Some((plan.latest.clone(), receiver));
        thread::spawn(move || {
            let search_path = std::env::var_os("PATH").unwrap_or_default();
            let result = install(&plan, &search_path);
            log_event(
                &plan.launcher_dir,
                &format!("update_install {} {result:?}", plan.latest),
            );
            let _ = sender.send(result);
        });
    }

    pub fn poll(&mut self) -> Option<Result<String, String>> {
        let (_, receiver) = self.running.as_ref()?;
        let result = match receiver.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("it stopped without an answer".to_string()),
            Ok(result) => result,
        };
        let (version, _) = self.running.take()?;
        if let Err(reason) = result {
            return Some(Err(reason));
        }
        self.ready = Some(version.clone());
        self.offer = RestartOffer::Open;
        Some(Ok(version))
    }

    pub fn find_offer(&self) -> Option<&str> {
        self.ready
            .as_deref()
            .filter(|_| self.offer == RestartOffer::Open)
    }

    pub fn offer_again_when_blocked(&mut self) {
        if self.offer == RestartOffer::Blocked {
            self.offer = RestartOffer::Open;
        }
    }
}

struct InstallLock(PathBuf);

impl InstallLock {
    fn take(launcher_dir: &Path) -> Result<InstallLock, String> {
        let path = launcher_dir.join("updating.lock");
        let is_taken = fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| {
                time.elapsed()
                    .is_ok_and(|age| age < Duration::from_secs(600))
            });
        if is_taken {
            return Err("another launcher window is installing it".to_string());
        }
        fs::write(&path, "").map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(InstallLock(path))
    }
}

impl Drop for InstallLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(windows)]
fn hide_from_terminal(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    command.creation_flags(0x0800_0000);
}

#[cfg(unix)]
fn hide_from_terminal(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    command.process_group(0);
}

fn read_installed_version(exe: &Path) -> Option<String> {
    let mut command = Command::new(exe);
    command.arg("--version").stdin(Stdio::null());
    hide_from_terminal(&mut command);
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let version = text.trim().strip_prefix("claude-launcher ")?;
    Some(version.to_string())
}

fn is_installed(plan: &InstallPlan) -> bool {
    read_installed_version(&plan.exe)
        .is_some_and(|version| version == plan.latest || is_newer(&version, &plan.latest))
}

fn build_npm_command(latest: &str, search_path: &OsStr) -> Result<Command, String> {
    let names: &[&str] = match cfg!(windows) {
        true => &["npm.cmd", "npm.exe"],
        false => &["npm"],
    };
    let npm = find_on_path(search_path, names, &|path| path.is_file())
        .ok_or("npm was not found on your PATH")?;
    let mut command = Command::new(npm);
    command
        .args(["i", "-g", "--prefer-online"])
        .arg(format!("@barandev/claude-launcher@{latest}"));
    Ok(command)
}

fn read_installer_reason(output: &str) -> Option<String> {
    let mut lines = output.lines();
    let mut reason = lines
        .find_map(|line| line.strip_prefix("install failed: "))?
        .to_string();
    while reason.ends_with(' ')
        && let Some(line) = lines.next()
    {
        reason.push_str(line);
    }
    Some(reason)
}

pub fn pick_error_line(output: &str) -> String {
    if let Some(reason) = read_installer_reason(output) {
        return reason;
    }
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let is_error = |line: &&&str| line.to_ascii_lowercase().contains("error");
    let line = lines.iter().find(is_error).or(lines.last());
    line.map_or("it gave no reason", |line| line).to_string()
}

fn run_install(plan: &InstallPlan, search_path: &OsStr) -> io::Result<Result<(), String>> {
    let mut command = match plan.kind {
        InstallKind::Npm => match build_npm_command(&plan.latest, search_path) {
            Ok(command) => command,
            Err(problem) => return Ok(Err(problem)),
        },
        _ => build_installer_command(cfg!(windows)),
    };
    command.stdin(Stdio::null());
    hide_from_terminal(&mut command);
    let output = command.output()?;
    let words = [output.stderr, output.stdout].concat();
    let words = String::from_utf8_lossy(&words);
    fs::write(plan.launcher_dir.join("update.log"), words.as_bytes())?;
    Ok(match output.status.success() {
        true => Ok(()),
        false => Err(pick_error_line(&words)),
    })
}

pub fn install(plan: &InstallPlan, search_path: &OsStr) -> Result<(), String> {
    if is_installed(plan) {
        return Ok(());
    }
    let _lock = InstallLock::take(&plan.launcher_dir)?;
    run_install(plan, search_path).map_err(|error| error.to_string())??;
    match is_installed(plan) {
        true => Ok(()),
        false => Err("the new version landed in another place".to_string()),
    }
}
