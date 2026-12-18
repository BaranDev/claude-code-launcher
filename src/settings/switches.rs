use super::Settings;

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
        read: |settings| settings.tab_status,
        flip: |settings| settings.tab_status = !settings.tab_status,
    },
];

pub fn flip_animations(settings: &mut Settings) {
    settings.animations = !settings.animations;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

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
        assert!(!Settings::load(launcher.path(), claude.path()).tab_status);
    }
}
