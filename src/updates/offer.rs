use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use super::check::{is_check_allowed, should_offer, start_update_check};
use super::install::{BackgroundInstall, InstallPlan};
use crate::app::find_launcher_dir;
use crate::settings::Settings;
use crate::setup::env::SetupEnv;
use crate::setup::update::{InstallKind, classify_install, fetch_latest_for, is_newer};

pub struct UpdateSession {
    pub kind: InstallKind,
    pub latest: Option<String>,
    pub is_shown: bool,
    pub failure: Option<String>,
    pub has_seen_keys: bool,
    pub is_first_picker: bool,
    pub is_requested: bool,
    pub is_old_claude_kept: bool,
    pub install: BackgroundInstall,
    pub exe: Option<PathBuf>,
    offered: Option<String>,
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
            is_requested: false,
            is_old_claude_kept: false,
            install: BackgroundInstall::default(),
            exe: None,
            offered: None,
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
        let receiver = start_update_check(launcher_dir.to_path_buf(), kind, false, move || {
            fetch_latest_for(kind)
        });
        UpdateSession::with_receiver(kind, receiver)
    }

    pub fn check_again(&mut self, launcher_dir: &Path, settings: &Settings) {
        if self.receiver.is_some() {
            return;
        }
        let fresh = UpdateSession::start(launcher_dir, settings, self.kind);
        if let Some(receiver) = fresh.receiver {
            self.expect_answer(receiver);
        }
    }

    pub(super) fn expect_answer(&mut self, receiver: Receiver<Result<String, String>>) {
        self.receiver = Some(receiver);
        self.has_seen_keys = false;
        self.is_first_picker = true;
    }

    pub fn start_install(&mut self, latest: &str) -> bool {
        let (Some(exe), Some(launcher_dir)) = (self.exe.clone(), find_launcher_dir()) else {
            return false;
        };
        self.install.start(InstallPlan {
            kind: self.kind,
            exe,
            latest: latest.to_string(),
            launcher_dir,
        });
        true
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
                self.is_shown = self.latest.is_some() && self.latest == self.offered;
                self.receiver = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.receiver = None,
        }
    }

    pub fn request_offer(&mut self, latest: String) {
        self.latest = Some(latest);
        self.is_shown = false;
        self.is_requested = true;
    }

    pub fn take_offer(
        &mut self,
        skip_version: &str,
        has_pressed_key: bool,
        is_first_picker: bool,
    ) -> Option<String> {
        if self.is_shown || self.failure.is_some() {
            return None;
        }
        let is_held_back = has_pressed_key && is_first_picker && !self.is_requested;
        if is_held_back {
            return None;
        }
        let latest = self.latest.clone()?;
        let current = env!("CARGO_PKG_VERSION");
        let is_wanted = match self.is_requested {
            true => is_newer(&latest, current),
            false => should_offer(&latest, current, skip_version),
        };
        if !is_wanted {
            return None;
        }
        self.is_shown = true;
        self.offered = Some(latest.clone());
        self.is_requested = false;
        Some(latest)
    }
}

pub fn check_again_after_chat(updates: &mut UpdateSession) {
    let Some(launcher_dir) = find_launcher_dir() else {
        return;
    };
    let claude_dir = launcher_dir.parent().unwrap_or(&launcher_dir);
    let settings = Settings::load(&launcher_dir, claude_dir);
    updates.check_again(&launcher_dir, &settings);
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
    UpdateSession {
        exe: env.current_exe,
        ..UpdateSession::start(&launcher_dir, &settings, kind)
    }
}
