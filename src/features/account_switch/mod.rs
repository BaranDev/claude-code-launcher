use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::account::limits::UsageLimits;
use crate::account::sign_in::read_usable_limits;
use crate::app::find_main_claude_dir;
use crate::features::popups::{Popup, PopupKind};
use crate::profiles::choose::{FullLimit, is_out_of_room};
use crate::profiles::switch_request::SwitchRequest;
use crate::profiles::{
    AtLimit, Profile, Profiles, find_next_account, find_open_name, has_left_at_limit,
    list_known_accounts,
};

#[cfg(test)]
mod tests;

const COUNTDOWN: Duration = Duration::from_secs(5);
const SHOWN_FOR: Duration = Duration::from_secs(15);
const CHECK_EVERY: Duration = Duration::from_secs(5 * 60);
const CHECK_WHEN_CLOSE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Full(FullLimit),
    HasRoomAgain,
    Chosen,
}

impl Reason {
    fn is_same_news(self, other: Reason) -> bool {
        match (self, other) {
            (Reason::Full(limit), Reason::Full(other)) => limit.is_same_news(other),
            _ => self == other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchOffer {
    pub from: String,
    pub to: Profile,
    pub reason: Reason,
    pub is_automatic: bool,
}

impl SwitchOffer {
    pub fn explain(&self) -> String {
        format!("{} {} has room.", self.tell_reason(), self.to.name)
    }

    fn tell_reason(&self) -> String {
        match self.reason {
            Reason::Full(limit) => limit.describe(&self.from),
            Reason::HasRoomAgain | Reason::Chosen => format!("{} has room again.", self.to.name),
        }
    }

    fn is_same_news(&self, other: &SwitchOffer) -> bool {
        self.is_automatic == other.is_automatic
            && (!self.is_automatic || self.to == other.to)
            && self.reason.is_same_news(other.reason)
    }

    fn find_length(&self) -> Duration {
        match self.is_automatic {
            true => COUNTDOWN,
            false => SHOWN_FOR,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SwitchCheck {
    pub offer: Option<SwitchOffer>,
    pub is_close: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchAnswer {
    Due,
    Asked,
}

fn is_close_to(profiles: &Profiles, limits: &UsageLimits) -> bool {
    let is_near = |used: Option<u8>, point: u8| used.is_some_and(|used| used + 10 >= point);
    let points = profiles.switch_at;
    is_near(
        limits.five_hour.map(|window| window.used_percent),
        points.five_hour_percent,
    ) || is_near(
        limits.seven_day.map(|window| window.used_percent),
        points.seven_day_percent,
    )
}

pub fn check_accounts(
    profiles: &Profiles,
    active_dir: &Path,
    main_dir: &Path,
    has_left_at_limit: bool,
    read_limits: &dyn Fn(&Path) -> Option<UsageLimits>,
) -> SwitchCheck {
    let nothing = SwitchCheck::default();
    if profiles.others.is_empty() || profiles.at_limit == AtLimit::Stay {
        return nothing;
    }
    let is_automatic = profiles.at_limit == AtLimit::Switch;
    let mut candidates = profiles.list_all(main_dir);
    let Some(active) = candidates
        .iter()
        .position(|profile| profile.dir == active_dir)
    else {
        return nothing;
    };
    let Some(limits) = read_limits(active_dir) else {
        return nothing;
    };
    let from = candidates.remove(active).name;
    let full = profiles.find_switch_reason(&limits);
    let reason = match (full, is_automatic && has_left_at_limit) {
        (Some(limit), _) => Some(Reason::Full(limit)),
        (None, true) => {
            candidates.truncate(active);
            Some(Reason::HasRoomAgain)
        }
        (None, false) => None,
    };
    let offer = reason.and_then(|reason| {
        let is_stuck = is_out_of_room(&limits);
        Some(SwitchOffer {
            from,
            to: profiles.pick_with_room(&candidates, is_stuck, read_limits)?,
            reason,
            is_automatic,
        })
    });
    SwitchCheck {
        offer,
        is_close: full.is_none() && is_close_to(profiles, &limits),
    }
}

pub struct AccountSwitch {
    launcher_dir: PathBuf,
    check_at: Instant,
    is_forced: bool,
    updated: Instant,
    receiver: Option<Receiver<SwitchCheck>>,
    offer: Option<SwitchOffer>,
    ends: Option<Instant>,
    refused: Option<Reason>,
    was_stopped: bool,
    answer: Option<SwitchAnswer>,
    requests_at: Instant,
    seen_request_ms: i64,
}

fn check_in_background(launcher_dir: &Path, is_forced: bool) -> Receiver<SwitchCheck> {
    let (sender, receiver) = mpsc::channel();
    let active_dir = launcher_dir.parent().unwrap_or(launcher_dir).to_path_buf();
    thread::spawn(move || {
        let check = find_main_claude_dir().map(|main_dir| {
            check_accounts(
                &Profiles::load(&main_dir.join("launcher")),
                &active_dir,
                &main_dir,
                has_left_at_limit(),
                &|dir| read_usable_limits(dir, is_forced && dir == active_dir),
            )
        });
        let _ = sender.send(check.unwrap_or_default());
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
            refused: None,
            was_stopped: false,
            answer: None,
            requests_at: now,
            seen_request_ms: jiff::Timestamp::now().as_millisecond(),
        }
    }

    pub fn check_soon(&mut self, is_forced: bool) {
        self.check_at = Instant::now();
        self.is_forced |= is_forced;
    }

    fn choose(&mut self, to: Profile) {
        self.offer = Some(SwitchOffer {
            from: find_open_name(&self.launcher_dir),
            to,
            reason: Reason::Chosen,
            is_automatic: false,
        });
        self.ends = None;
        self.answer = Some(SwitchAnswer::Due);
    }

    fn follow_requests(&mut self) {
        if Instant::now() < self.requests_at {
            return;
        }
        self.requests_at = Instant::now() + Duration::from_secs(1);
        let request = SwitchRequest::read(&self.launcher_dir)
            .filter(|request| request.asked_ms > self.seen_request_ms);
        let Some(request) = request else {
            return;
        };
        self.seen_request_ms = request.asked_ms;
        let named = request.dir.as_ref().map(|dir| {
            let mut known = list_known_accounts().into_iter();
            known.find(|profile| profile.dir == *dir)
        });
        let wanted = named
            .unwrap_or_else(|| find_next_account(&self.launcher_dir).map(|(_, next)| next))
            .filter(|profile| profile.dir.join("launcher") != self.launcher_dir);
        if let Some(wanted) = wanted {
            self.choose(wanted);
        }
    }

    pub fn update(&mut self) {
        self.follow_requests();
        self.follow_check();
        self.follow_countdown(Instant::now());
    }

    fn follow_check(&mut self) {
        let news = self.receiver.as_ref().map(Receiver::try_recv);
        match news {
            Some(Err(TryRecvError::Empty)) => return,
            Some(answer) => {
                self.receiver = None;
                let check = answer.unwrap_or_default();
                if check.is_close {
                    self.check_at = Instant::now() + CHECK_WHEN_CLOSE;
                    self.is_forced = true;
                }
                self.take_offer(check.offer);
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
        if self.answer.is_some() {
            return;
        }
        let Some(offer) = offer else {
            self.refused = None;
            self.drop_offer();
            return;
        };
        if !offer.is_automatic && self.has_refused(offer.reason) {
            return;
        }
        let is_same = self
            .offer
            .as_ref()
            .is_some_and(|shown| shown.is_same_news(&offer));
        if !is_same {
            self.drop_offer();
        }
        self.offer = Some(offer);
    }

    fn drop_offer(&mut self) {
        self.offer = None;
        self.ends = None;
        self.answer = None;
    }

    fn follow_countdown(&mut self, now: Instant) {
        let last_seen = std::mem::replace(&mut self.updated, now);
        let Some(offer) = self.offer.as_ref().filter(|_| self.answer.is_none()) else {
            return;
        };
        let gap = now.duration_since(last_seen);
        let was_hidden = gap > Duration::from_secs(1);
        let ends = match self.ends {
            Some(ends) if was_hidden && ends > last_seen => ends + gap,
            Some(ends) => ends,
            None => now + offer.find_length(),
        };
        self.ends = Some(ends);
        if offer.is_automatic && now >= ends {
            self.answer = Some(SwitchAnswer::Due);
        }
    }

    pub fn has_refused(&self, reason: Reason) -> bool {
        self.refused
            .is_some_and(|refused| refused.is_same_news(reason))
    }

    pub fn refuse_reason(&mut self, reason: Reason) {
        self.refused = Some(reason);
        self.drop_offer();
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
            if let Some((_, next)) = find_next_account(&self.launcher_dir) {
                self.choose(next);
            }
            return;
        };
        match offer.is_automatic {
            true => self.stop(),
            false => self.answer = Some(SwitchAnswer::Asked),
        }
    }

    fn stop(&mut self) {
        self.refuse();
        self.receiver = None;
        self.was_stopped = true;
    }

    pub fn take_stop(&mut self) -> bool {
        std::mem::take(&mut self.was_stopped)
    }

    pub fn refuse(&mut self) {
        if let Some(offer) = &self.offer {
            self.refuse_reason(offer.reason);
        }
    }

    pub fn build_popup(&self, now: Instant) -> Option<(Popup, f32)> {
        let offer = self.offer.as_ref()?;
        if offer.reason == Reason::Chosen {
            return None;
        }
        let length = offer.find_length();
        let left = self
            .ends
            .map_or(length, |ends| ends.saturating_duration_since(now));
        let (title, text, help) = match offer.is_automatic {
            true => (
                "Auto switch",
                format!(
                    "{} {} opens in {}.",
                    offer.tell_reason(),
                    offer.to.name,
                    left.as_secs_f32().ceil()
                ),
                "Click or F2 then c turns this off".to_string(),
            ),
            false => (
                "Switch accounts?",
                offer.explain(),
                "F2 then c opens Accounts, or click".to_string(),
            ),
        };
        let popup = Popup {
            title: title.to_string(),
            help,
            ..Popup::new(PopupKind::Attention, &text)
        };
        let share = left.as_secs_f32() / length.as_secs_f32();
        (offer.is_automatic || !left.is_zero()).then_some((popup, share.min(1.0)))
    }
}
