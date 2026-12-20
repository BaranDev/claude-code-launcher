use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};

use super::check::{is_check_allowed, should_offer, start_update_check};
use crate::app::find_launcher_dir;
use crate::features::settings_panel::setup_rows::SetupEnv;
use crate::settings::Settings;
use crate::setup::update::{InstallKind, classify_install, fetch_latest_for};

pub struct UpdateSession {
    pub kind: InstallKind,
    pub latest: Option<String>,
    pub is_shown: bool,
    pub failure: Option<String>,
    pub has_seen_keys: bool,
    pub is_first_picker: bool,
    receiver: Option<Receiver<Result<String, String>>>,
}

impl UpdateSession {
    pub fn idle(kind: InstallKind) -> UpdateSession {
        UpdateSession {
            kind,
            latest: None,
            is_shown: false,
            failure: None,
            has_seen_keys: false,
            is_first_picker: true,
            receiver: None,
        }
    }

    pub fn with_receiver(
        kind: InstallKind,
        receiver: Receiver<Result<String, String>>,
    ) -> UpdateSession {
        UpdateSession {
            receiver: Some(receiver),
            ..UpdateSession::idle(kind)
        }
    }

    pub fn start(launcher_dir: &Path, settings: &Settings, kind: InstallKind) -> UpdateSession {
        let is_allowed = is_check_allowed(settings.update_check, &|name| std::env::var(name).ok());
        if !is_allowed {
            return UpdateSession::idle(kind);
        }
        let receiver = start_update_check(launcher_dir.to_path_buf(), false, move || {
            fetch_latest_for(kind)
        });
        UpdateSession::with_receiver(kind, receiver)
    }

    pub fn note_key_pressed(&mut self) {
        self.has_seen_keys = true;
    }

    pub fn finish_picker(&mut self, is_skin_switch: bool) {
        if !is_skin_switch {
            self.is_first_picker = false;
        }
    }

    pub fn poll(&mut self) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                self.latest = result.ok();
                self.receiver = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.receiver = None,
        }
    }

    pub fn take_offer(
        &mut self,
        skip_version: &str,
        has_pressed_key: bool,
        is_first_picker: bool,
    ) -> Option<String> {
        if self.is_shown || self.failure.is_some() || (has_pressed_key && is_first_picker) {
            return None;
        }
        let latest = self.latest.clone()?;
        if !should_offer(&latest, env!("CARGO_PKG_VERSION"), skip_version) {
            return None;
        }
        self.is_shown = true;
        Some(latest)
    }
}

pub fn start_for_this_run() -> UpdateSession {
    let Some(launcher_dir) = find_launcher_dir() else {
        return UpdateSession::idle(InstallKind::Other);
    };
    let claude_dir = launcher_dir.parent().unwrap_or(&launcher_dir);
    let settings = Settings::load(&launcher_dir, claude_dir);
    let env = SetupEnv::detect(&launcher_dir);
    let kind = env
        .current_exe
        .as_deref()
        .map_or(InstallKind::Other, |exe| {
            classify_install(exe, &env.find_install_dir())
        });
    UpdateSession::start(&launcher_dir, &settings, kind)
}
