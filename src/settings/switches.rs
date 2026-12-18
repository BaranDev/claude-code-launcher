use super::Settings;

pub struct Switch {
    pub name: &'static str,
    pub hint: &'static str,
    pub read: fn(&Settings) -> bool,
    pub flip: fn(&mut Settings),
}

pub const SWITCHES: [Switch; 1] = [Switch {
    name: "Animations",
    hint: "intro, outro and the sun",
    read: |settings| settings.animations,
    flip: flip_animations,
}];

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
}
