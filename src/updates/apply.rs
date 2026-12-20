use std::process::Command;

use crate::app::find_launcher_dir;
use crate::features::settings_panel::setup_env::SetupEnv;
use crate::setup::update::{InstallKind, run_installer_and_clean_up};

#[derive(Debug, PartialEq)]
pub enum UpdateEnd {
    Restarted(i32),
    HandedOff,
    Failed(String),
}

pub fn describe_update_failure(reason: &str, current: &str) -> String {
    format!("Update failed, {reason}. Still on {current}.")
}

fn restart_installed_copy() -> Result<i32, String> {
    let launcher_dir = find_launcher_dir().ok_or("could not find your home folder")?;
    let exe = std::env::current_exe()
        .map_err(|error| format!("could not find the launcher program: {error}"))?;
    let name = exe
        .file_name()
        .ok_or("could not find the launcher program name")?;
    let install_dir = SetupEnv::detect(&launcher_dir).find_install_dir();
    let run = run_installer_and_clean_up(&exe, &install_dir);
    if let Some(error) = run.cleanup_failure {
        eprintln!("claude-launcher: {error}");
    }
    run.installed?;
    let status = Command::new(install_dir.join(name))
        .status()
        .map_err(|error| format!("could not restart the launcher: {error}"))?;
    Ok(status.code().unwrap_or(1))
}

pub fn apply_update(kind: InstallKind, latest: &str) -> UpdateEnd {
    match kind {
        InstallKind::Npm | InstallKind::Npx => UpdateEnd::HandedOff,
        InstallKind::Installer => {
            println!("Updating claude-launcher to {latest}");
            match restart_installed_copy() {
                Ok(code) => UpdateEnd::Restarted(code),
                Err(reason) => UpdateEnd::Failed(reason),
            }
        }
        InstallKind::Cargo => UpdateEnd::Failed(
            "update it with cargo install --git https://github.com/BaranDev/claude-code-launcher"
                .to_string(),
        ),
        InstallKind::Other => UpdateEnd::Failed(
            "update it the way you installed it, see https://github.com/BaranDev/claude-code-launcher#update"
                .to_string(),
        ),
    }
}
