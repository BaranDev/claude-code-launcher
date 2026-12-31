use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::account::limits::UsageLimits;
use crate::account::sign_in::read_usable_limits;
use crate::app::find_main_claude_dir;
use crate::features::popups::{Popup, PopupKind};
use crate::profiles::choose::is_at_limit;
use crate::profiles::{AtLimit, Profile, Profiles, has_left_at_limit};

#[cfg(test)]
mod tests;

const COUNTDOWN: Duration = Duration::from_secs(5);
const CHECK_EVERY: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    AtLimit,
    HasRoomAgain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchOffer {
    pub from: String,
    pub to: Profile,
    pub reason: Reason,
    pub is_automatic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchAnswer {
    Due,
    Asked,
}

pub fn find_offer(
    profiles: &Profiles,
    active_dir: &Path,
    main_dir: &Path,
    has_left_at_limit: bool,
    read_limits: &dyn Fn(&Path, bool) -> Option<UsageLimits>,
) -> Option<SwitchOffer> {
    if profiles.others.is_empty() || profiles.at_limit == AtLimit::Stay {
        return None;
    }
    let is_automatic = profiles.at_limit == AtLimit::Switch;
    let all = profiles.list_all(main_dir);
    let active = all.iter().position(|profile| profile.dir == active_dir)?;
    let is_full = is_at_limit(&read_limits(active_dir, true)?);
    let (candidates, reason) = match (is_full, is_automatic && has_left_at_limit) {
        (true, _) => (all.as_slice(), Reason::AtLimit),
        (false, true) => (&all[..active], Reason::HasRoomAgain),
        (false, false) => return None,
    };
    let has_room = |profile: &&Profile| {
        profile.dir != active_dir
            && read_limits(&profile.dir, false).is_some_and(|limits| !is_at_limit(&limits))
    };
    let to = candidates.iter().find(has_room)?.clone();
    Some(SwitchOffer {
        from: all[active].name.clone(),
        to,
        reason,
        is_automatic,
    })
}

pub struct AccountSwitch {
    launcher_dir: PathBuf,
    check_at: Instant,
    is_forced: bool,
    updated: Instant,
    receiver: Option<Receiver<Option<SwitchOffer>>>,
    offer: Option<SwitchOffer>,
    ends: Option<Instant>,
    waits_for: Option<String>,
    problem: Option<String>,
    refused: Option<PathBuf>,
    answer: Option<SwitchAnswer>,
}

fn check_in_background(launcher_dir: &Path, is_forced: bool) -> Receiver<Option<SwitchOffer>> {
    let (sender, receiver) = mpsc::channel();
    let active_dir = launcher_dir.parent().unwrap_or(launcher_dir).to_path_buf();
    thread::spawn(move || {
        let offer = find_main_claude_dir().and_then(|main_dir| {
            find_offer(
                &Profiles::load(&main_dir.join("launcher")),
                &active_dir,
                &main_dir,
                has_left_at_limit(),
                &|dir, is_active| read_usable_limits(dir, is_active && is_forced),
            )
        });
        let _ = sender.send(offer);
    });
    receiver
}

impl AccountSwitch {
    pub fn new(launcher_dir: &Path) -> AccountSwitch {
        let now = Instant::now();
        AccountSwitch {
            launcher_dir: launcher_dir.to_path_buf(),
            check_at: now + Duration::from_secs(20),
            is_forced: false,
            updated: now,
            receiver: None,
            offer: None,
            ends: None,
            waits_for: None,
            problem: None,
            refused: None,
            answer: None,
        }
    }

    pub fn check_soon(&mut self, is_forced: bool) {
        self.check_at = Instant::now();
        self.is_forced |= is_forced;
    }

    pub fn update(&mut self, busy_chat: Option<String>) {
        self.follow_check();
        self.follow_countdown(busy_chat, Instant::now());
    }

    fn follow_check(&mut self) {
        let news = self.receiver.as_ref().map(Receiver::try_recv);
        match news {
            Some(Err(TryRecvError::Empty)) => return,
            Some(answer) => {
                self.receiver = None;
                self.take_offer(answer.unwrap_or_default());
            }
            None => {}
        }
        if Instant::now() < self.check_at {
            return;
        }
        self.check_at = Instant::now() + CHECK_EVERY;
        let is_forced = std::mem::take(&mut self.is_forced);
        self.receiver = Some(check_in_background(&self.launcher_dir, is_forced));
    }

    fn take_offer(&mut self, offer: Option<SwitchOffer>) {
        let Some(offer) = offer else {
            self.refused = None;
            self.drop_offer();
            return;
        };
        if self.refused.as_ref() == Some(&offer.to.dir) || self.offer.as_ref() == Some(&offer) {
            return;
        }
        self.drop_offer();
        self.offer = Some(offer);
    }

    fn drop_offer(&mut self) {
        self.offer = None;
        self.ends = None;
        self.waits_for = None;
        self.problem = None;
        self.answer = None;
    }

    fn follow_countdown(&mut self, busy_chat: Option<String>, now: Instant) {
        let gap = now.duration_since(self.updated);
        self.updated = now;
        let is_automatic = self.offer.as_ref().is_some_and(|offer| offer.is_automatic);
        if !is_automatic || self.problem.is_some() || self.answer.is_some() {
            return;
        }
        self.waits_for = busy_chat;
        if self.waits_for.is_some() {
            self.ends = None;
            return;
        }
        let was_hidden = gap > Duration::from_secs(1);
        let ends = match self.ends {
            Some(ends) if was_hidden => ends + gap,
            Some(ends) => ends,
            None => now + COUNTDOWN,
        };
        self.ends = Some(ends);
        if now >= ends {
            self.answer = Some(SwitchAnswer::Due);
        }
    }

    pub fn offer(&self) -> Option<&SwitchOffer> {
        self.offer.as_ref()
    }

    pub fn has_answer(&self) -> bool {
        self.answer.is_some()
    }

    pub fn take_answer(&mut self) -> Option<SwitchAnswer> {
        self.answer.take()
    }

    pub fn press(&mut self) {
        let Some(offer) = &self.offer else {
            return;
        };
        match (offer.is_automatic, &self.problem) {
            (_, Some(_)) => self.answer = Some(SwitchAnswer::Due),
            (true, None) => self.refuse(),
            (false, None) => self.answer = Some(SwitchAnswer::Asked),
        }
    }

    pub fn refuse(&mut self) {
        self.refused = self.offer.as_ref().map(|offer| offer.to.dir.clone());
        self.drop_offer();
    }

    pub fn hold(&mut self, problem: String) {
        self.ends = None;
        self.waits_for = None;
        self.problem = Some(problem);
    }

    pub fn build_popup(&self, now: Instant) -> Option<(Popup, f32)> {
        let offer = self.offer.as_ref()?;
        let (from, to) = (&offer.from, &offer.to.name);
        let why = match offer.reason {
            Reason::AtLimit => format!("{from} is at its limit."),
            Reason::HasRoomAgain => format!("{to} has room again."),
        };
        let left = self.ends.map(|ends| ends.saturating_duration_since(now));
        let next = match (&self.problem, &self.waits_for, left) {
            (Some(problem), ..) => format!("{to} is next. {problem}"),
            (_, Some(chat), _) => format!("{to} opens when {chat} is done."),
            (_, _, Some(left)) => format!("{to} opens in {}.", left.as_secs_f32().ceil()),
            _ => format!("{to} is next."),
        };
        let help = match (offer.is_automatic, &self.problem) {
            (_, Some(_)) => "F2 then c tries again, or click".to_string(),
            (true, None) => format!("F2 then c stays on {from}, or click"),
            (false, None) => "F2 then c switches, or click".to_string(),
        };
        let share = left.map_or(1.0, |left| left.as_secs_f32() / COUNTDOWN.as_secs_f32());
        let popup = Popup {
            title: "Switch accounts".to_string(),
            help,
            ..Popup::new(PopupKind::Attention, &format!("{why} {next}"))
        };
        Some((popup, share.min(1.0)))
    }
}
