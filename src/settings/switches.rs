use super::{Settings, TabStatus};

pub struct Switch {
    pub name: &'static str,
    pub hint: &'static str,
    pub read: fn(&Settings) -> bool,
    pub flip: fn(&mut Settings),
}

pub const SWITCHES: [Switch; 2] = [
    Switch {
        name: "Animations",
        hint: "intro, outro and the sun",
        read: |settings| settings.animations,
        flip: flip_animations,
    },
    Switch {
        name: "Tab status",
        hint: "ring and ! on the tab while Claude waits",
        read: |settings| settings.tab_status != TabStatus::Off,
        flip: flip_tab_status,
    },
];

pub fn flip_tab_status(settings: &mut Settings) {
    settings.tab_status = match settings.tab_status {
        TabStatus::Launcher => TabStatus::Off,
        TabStatus::Everywhere | TabStatus::Off => TabStatus::Launcher,
    };
}

pub fn flip_animations(settings: &mut Settings) {
    settings.animations = !settings.animations;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, TabStatus};

    #[test]
    fn every_switch_flips_and_reads_back() {
        for switch in &SWITCHES {
            let mut settings = Settings::default();
            let before = (switch.read)(&settings);
            (switch.flip)(&mut settings);
            assert_ne!((switch.read)(&settings), before, "{}", switch.name);
            (switch.flip)(&mut settings);
            assert_eq!((switch.read)(&settings), before, "{}", switch.name);
            assert!(!switch.hint.is_empty(), "{}", switch.name);
        }
    }

    #[test]
    fn tab_status_switch_flips_and_saves() {
        let switch = SWITCHES
            .iter()
            .find(|switch| switch.name == "Tab status")
            .unwrap();
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        assert!((switch.read)(&settings));
        (switch.flip)(&mut settings);
        settings.save(launcher.path()).unwrap();
        assert_eq!(
            Settings::load(launcher.path(), claude.path()).tab_status,
            TabStatus::Off
        );
    }

    #[test]
    fn tab_status_switch_reads_on_for_everywhere_and_flips_it_to_launcher() {
        let switch = SWITCHES
            .iter()
            .find(|switch| switch.name == "Tab status")
            .unwrap();
        let mut settings = Settings {
            tab_status: TabStatus::Everywhere,
            ..Settings::default()
        };
        assert!((switch.read)(&settings));
        (switch.flip)(&mut settings);
        assert_eq!(settings.tab_status, TabStatus::Launcher);
    }
}
