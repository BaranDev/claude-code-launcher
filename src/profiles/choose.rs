use std::path::Path;

use super::{AtLimit, MAIN_NAME, Profile, Profiles};
use crate::account::limits::UsageLimits;

pub fn is_at_limit(limits: &UsageLimits) -> bool {
    [limits.five_hour, limits.seven_day]
        .into_iter()
        .flatten()
        .any(|window| window.used_percent >= 100)
}

fn is_inside(folder: &Path, parent: &Path) -> bool {
    folder.starts_with(parent)
}

impl Profiles {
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
        read_limits: &dyn Fn(&Path) -> UsageLimits,
    ) -> Option<Profile> {
        let may_switch = self.at_limit != AtLimit::Stay && self.find_rule_for(folder).is_none();
        if !may_switch {
            return None;
        }
        let all = self.list_all(main_dir);
        let active = all
            .iter()
            .position(|profile| profile.dir == active_dir)
            .unwrap_or(0);
        (1..all.len())
            .map(|step| &all[(active + step) % all.len()])
            .find(|profile| !is_at_limit(&read_limits(&profile.dir.join("launcher"))))
            .cloned()
    }
}

pub fn describe_active(name: &str) -> Option<String> {
    (name != MAIN_NAME).then(|| name.to_string())
}
