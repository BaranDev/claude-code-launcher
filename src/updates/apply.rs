use std::path::Path;
use std::process::Command;

use crate::setup::uninstall::schedule_cleanup;
use crate::setup::update::{InstallKind, find_aside_copies_to_clean};

#[derive(Debug, PartialEq)]
pub enum UpdateEnd {
    HandedOff,
    Failed(String),
}

pub fn describe_update_failure(reason: &str, current: &str) -> String {
    format!("Update failed, {reason}. Still on {current}.")
}

pub fn start_new_version(exe: &Path) -> Result<i32, String> {
    let status = Command::new(exe)
        .status()
        .map_err(|error| format!("could not restart the launcher, {error}"))?;
    let copies = find_aside_copies_to_clean(exe);
    if !copies.is_empty() {
        let _ = schedule_cleanup(&copies, exe.parent().unwrap_or(exe));
    }
    Ok(status.code().unwrap_or(1))
}

pub fn apply_update(kind: InstallKind) -> UpdateEnd {
    match kind {
        InstallKind::Npm | InstallKind::Npx => UpdateEnd::HandedOff,
        InstallKind::Cargo => UpdateEnd::Failed(
            "update it with cargo install --git https://github.com/BaranDev/claude-code-launcher"
                .to_string(),
        ),
        InstallKind::Installer | InstallKind::Other => UpdateEnd::Failed(
            "update it the way you installed it, see https://github.com/BaranDev/claude-code-launcher#update"
                .to_string(),
        ),
    }
}
