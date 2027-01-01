use std::path::Path;

use super::{AtLimit, Profile, Profiles, SwitchPoints};
use crate::account::limits::{LimitWindow, UsageLimits};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullLimit {
    FiveHour(u8),
    SevenDay(u8),
}

impl FullLimit {
    pub fn describe(self, account: &str) -> String {
        match self {
            FullLimit::FiveHour(used) => format!("{account} used {used}% of its 5 hours."),
            FullLimit::SevenDay(used) => format!("{account} used {used}% of its week."),
        }
    }

    pub fn is_same_news(self, other: FullLimit) -> bool {
        match (self, other) {
            (FullLimit::FiveHour(used), FullLimit::FiveHour(other))
            | (FullLimit::SevenDay(used), FullLimit::SevenDay(other)) => {
                (used >= 100) == (other >= 100)
            }
            _ => false,
        }
    }
}

const FULL: SwitchPoints = SwitchPoints {
    five_hour_percent: 100,
    seven_day_percent: 100,
};

fn find_full_limit(limits: &UsageLimits, points: SwitchPoints) -> Option<FullLimit> {
    let reached = |window: Option<LimitWindow>, point: u8| {
        window
            .map(|window| window.used_percent)
            .filter(|used| *used >= point)
    };
    reached(limits.seven_day, points.seven_day_percent)
        .map(FullLimit::SevenDay)
        .or_else(|| reached(limits.five_hour, points.five_hour_percent).map(FullLimit::FiveHour))
}

fn is_inside(folder: &Path, parent: &Path) -> bool {
    folder.starts_with(parent)
}

impl Profiles {
    pub fn find_switch_reason(&self, limits: &UsageLimits) -> Option<FullLimit> {
        find_full_limit(limits, self.switch_at)
    }

    pub fn pick_with_room(
        &self,
        candidates: &[Profile],
        is_stuck: bool,
        read_limits: &dyn Fn(&Path) -> Option<UsageLimits>,
    ) -> Option<Profile> {
        let known: Vec<(&Profile, UsageLimits)> = candidates
            .iter()
            .filter_map(|profile| Some((profile, read_limits(&profile.dir)?)))
            .collect();
        let has_room = |limits: &UsageLimits| self.find_switch_reason(limits).is_none();
        let has_a_little = |limits: &UsageLimits| find_full_limit(limits, FULL).is_none();
        known
            .iter()
            .find(|(_, limits)| has_room(limits))
            .or_else(|| {
                known
                    .iter()
                    .filter(|_| is_stuck)
                    .find(|(_, limits)| has_a_little(limits))
            })
            .map(|(profile, _)| (*profile).clone())
    }

    pub fn find_rule_for(&self, folder: &Path) -> Option<&str> {
        self.folders
            .iter()
            .filter(|rule| is_inside(folder, &rule.folder))
            .max_by_key(|rule| rule.folder.components().count())
            .map(|rule| rule.profile.as_str())
    }

    pub fn find_profile_for_folder(
        &self,
        folder: &Path,
        active_dir: &Path,
        main_dir: &Path,
    ) -> Option<Profile> {
        let wanted = self.find_rule_for(folder)?;
        self.list_all(main_dir)
            .into_iter()
            .find(|profile| profile.name == wanted && profile.dir != active_dir)
    }

    pub fn find_profile_with_room(
        &self,
        folder: &Path,
        active_dir: &Path,
        main_dir: &Path,
        is_stuck: bool,
        read_limits: &dyn Fn(&Path) -> Option<UsageLimits>,
    ) -> Option<Profile> {
        let may_switch = self.at_limit != AtLimit::Stay && self.find_rule_for(folder).is_none();
        if !may_switch {
            return None;
        }
        let mut others = self.list_all(main_dir);
        others.retain(|profile| profile.dir != active_dir);
        self.pick_with_room(&others, is_stuck, read_limits)
    }
}

pub fn is_out_of_room(limits: &UsageLimits) -> bool {
    find_full_limit(limits, FULL).is_some()
}
