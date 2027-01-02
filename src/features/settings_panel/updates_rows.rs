use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use super::SettingsState;
use crate::setup::update::{InstallKind, is_newer};
use crate::updates::check::start_update_check;

pub struct CheckOutcome {
    pub message: String,
    pub found: Option<String>,
}

pub fn describe_check(result: &Result<String, String>, current: &str) -> CheckOutcome {
    match result {
        Ok(latest) if is_newer(latest, current) => CheckOutcome {
            message: format!("claude-launcher {latest} is out. Press enter to see it."),
            found: Some(latest.clone()),
        },
        Ok(_) => CheckOutcome {
            message: "You have the newest version.".to_string(),
            found: None,
        },
        Err(reason) => CheckOutcome {
            message: format!("Could not check, {reason}."),
            found: None,
        },
    }
}

pub fn begin_check(
    state: &mut SettingsState,
    launcher_dir: PathBuf,
    kind: InstallKind,
    fetch: impl FnOnce() -> Result<String, String> + Send + 'static,
) -> Receiver<Result<String, String>> {
    state.message = Some("Checking for updates...".to_string());
    state.found_update = None;
    start_update_check(launcher_dir, kind, true, fetch)
}

pub fn finish_check(
    state: &mut SettingsState,
    pending: &mut Option<Receiver<Result<String, String>>>,
    current: &str,
) -> bool {
    let Some(receiver) = pending else {
        return false;
    };
    let result = match receiver.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err("the check stopped".to_string()),
    };
    *pending = None;
    let outcome = describe_check(&result, current);
    state.message = Some(outcome.message);
    state.found_update = outcome.found;
    true
}
