use std::path::{Path, PathBuf};
use std::process::Command;

use super::aside::list_aside_copies;
use super::uninstall::schedule_cleanup;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    Installer,
    Npx,
    Npm,
    Cargo,
    Winget,
    Homebrew,
    Scoop,
    Chocolatey,
    Other,
}

pub fn parse_version(text: &str) -> Option<[u64; 3]> {
    let parts: Vec<u64> = text
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

fn is_same_folder(first: &Path, second: &Path) -> bool {
    match (first.canonicalize(), second.canonicalize()) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

fn is_inside(exe: &Path, folders: &[&str]) -> bool {
    let real = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let parts: Vec<_> = real.iter().collect();
    parts.windows(folders.len()).any(|window| window == folders)
}

pub fn classify_install(exe: &Path, install_dir: &Path) -> InstallKind {
    let text = exe.to_string_lossy();
    let is_in_install_dir = exe
        .parent()
        .is_some_and(|folder| is_same_folder(folder, install_dir));
    if is_in_install_dir {
        return InstallKind::Installer;
    }
    if text.contains("_npx") {
        return InstallKind::Npx;
    }
    if text.contains("node_modules") {
        return InstallKind::Npm;
    }
    if text.contains(".cargo") {
        return InstallKind::Cargo;
    }
    if text.contains("WinGet") {
        return InstallKind::Winget;
    }
    if is_inside(exe, &["Cellar"]) {
        return InstallKind::Homebrew;
    }
    if is_inside(exe, &["scoop", "apps"]) {
        return InstallKind::Scoop;
    }
    if is_inside(exe, &["lib", "claude-code-launcher", "tools"]) {
        return InstallKind::Chocolatey;
    }
    InstallKind::Other
}

pub fn read_release_version(json: &str) -> Option<String> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = release["tag_name"].as_str()?.trim_start_matches('v');
    parse_version(version).map(|_| version.to_string())
}

pub fn run_and_capture(command: &mut Command) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|error| format!("could not run curl: {error}"))?;
    match output.status.success() {
        true => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        false => Err(format!(
            "could not reach GitHub: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

pub fn fetch_latest_version() -> Result<String, String> {
    let json = run_and_capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "10",
        "-H",
        "Accept: application/vnd.github+json",
        "https://api.github.com/repos/BaranDev/claude-code-launcher/releases/latest",
    ]))?;
    read_release_version(&json).ok_or_else(|| "GitHub sent no usable release version".to_string())
}

pub fn read_npm_version(json: &str) -> Option<String> {
    let reply: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = reply["version"].as_str()?;
    parse_version(version).map(|_| version.to_string())
}

pub fn fetch_npm_version() -> Result<String, String> {
    let json = run_and_capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "10",
        "https://registry.npmjs.org/@barandev/claude-launcher/latest",
    ]))?;
    read_npm_version(&json).ok_or_else(|| "npm sent no usable version".to_string())
}

pub fn read_winget_version(json: &str) -> Option<String> {
    let folders: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    folders
        .iter()
        .filter_map(|folder| folder["name"].as_str())
        .filter(|name| parse_version(name).is_some())
        .max_by_key(|name| parse_version(name))
        .map(str::to_string)
}

fn fetch_winget_version() -> Result<String, String> {
    let json = run_and_capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "10",
        "-H",
        "Accept: application/vnd.github+json",
        "https://api.github.com/repos/microsoft/winget-pkgs/contents/manifests/b/BaranDev/ClaudeCodeLauncher",
    ]))?;
    read_winget_version(&json).ok_or_else(|| "winget has no usable version".to_string())
}

pub fn read_chocolatey_version(xml: &str) -> Option<String> {
    let (_, rest) = xml.split_once("<d:Version>")?;
    let (version, _) = rest.split_once("</d:Version>")?;
    parse_version(version).map(|_| version.to_string())
}

fn fetch_chocolatey_version() -> Result<String, String> {
    let xml = run_and_capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "10",
        "https://community.chocolatey.org/api/v2/Packages()?$filter=Id%20eq%20%27claude-code-launcher%27%20and%20IsLatestVersion&$select=Version",
    ]))?;
    read_chocolatey_version(&xml).ok_or_else(|| "Chocolatey has no usable version".to_string())
}

pub fn fetch_latest_for(kind: InstallKind) -> Result<String, String> {
    match kind {
        InstallKind::Npm | InstallKind::Npx => fetch_npm_version(),
        InstallKind::Winget => fetch_winget_version(),
        InstallKind::Chocolatey => fetch_chocolatey_version(),
        _ => fetch_latest_version(),
    }
}

pub fn build_installer_command(is_windows: bool) -> Command {
    let (program, args): (&str, &[&str]) = match is_windows {
        true => (
            "powershell.exe",
            &[
                "-NoProfile",
                "-Command",
                "irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex",
            ],
        ),
        false => (
            "sh",
            &[
                "-c",
                "script=$(curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh) && sh -c \"$script\"",
            ],
        ),
    };
    let mut command = Command::new(program);
    command.args(args).env_remove("PSModulePath");
    command
}

fn run_installer(is_windows: bool) -> Result<(), String> {
    let status = build_installer_command(is_windows)
        .status()
        .map_err(|error| format!("could not start the installer: {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err("the installer failed, see its message above".to_string()),
    }
}

pub fn find_aside_copies_to_clean(exe: &Path) -> Vec<PathBuf> {
    let folder = exe.parent().unwrap_or(Path::new(""));
    let mut copies: Vec<PathBuf> = [
        exe,
        &folder.join("claude-launcher.exe"),
        &folder.join("ccl.exe"),
    ]
    .into_iter()
    .flat_map(list_aside_copies)
    .collect();
    copies.sort();
    copies.dedup();
    copies
}

pub struct InstallRun {
    pub installed: Result<(), String>,
    pub cleanup_failure: Option<String>,
}

pub fn run_installer_and_clean_up(exe: &Path, install_dir: &Path) -> InstallRun {
    let installed = run_installer(cfg!(windows));
    let copies = find_aside_copies_to_clean(exe);
    let cleanup_failure = (!copies.is_empty())
        .then(|| schedule_cleanup(&copies, install_dir))
        .and_then(Result::err);
    InstallRun {
        installed,
        cleanup_failure,
    }
}

pub fn find_store_command(kind: InstallKind) -> Option<&'static str> {
    match kind {
        InstallKind::Cargo => Some("cargo install --force claude-code-launcher"),
        InstallKind::Winget => Some("winget upgrade BaranDev.ClaudeCodeLauncher"),
        InstallKind::Homebrew => Some("brew upgrade claude-code-launcher"),
        InstallKind::Scoop => Some("scoop update claude-code-launcher"),
        InstallKind::Chocolatey => Some("choco upgrade claude-code-launcher"),
        _ => None,
    }
}

pub fn describe_manual_update(kind: InstallKind) -> String {
    if let Some(command) = find_store_command(kind) {
        return format!("Update it with: {command}");
    }
    let text = match kind {
        InstallKind::Npx => "npx @barandev/claude-launcher@latest always runs the newest version.",
        InstallKind::Npm => "Update it with: npm i -g @barandev/claude-launcher@latest",
        _ => {
            "Update it the way you installed it: https://github.com/BaranDev/claude-code-launcher#update"
        }
    };
    text.to_string()
}
