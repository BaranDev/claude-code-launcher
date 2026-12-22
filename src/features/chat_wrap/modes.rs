use std::collections::BTreeSet;

use super::sniff::InputModes;

#[derive(Default)]
pub struct MirroredModes {
    pub win32_input: bool,
    pub focus: bool,
    pub bracketed_paste: bool,
    pub mouse_modes: BTreeSet<u16>,
    pub kitty_flags: Vec<u32>,
    pub inactive_kitty_flags: Vec<u32>,
    pub is_alt_screen: bool,
}

impl MirroredModes {
    pub fn sync(&mut self, wanted: &InputModes, is_mouse_allowed: bool, out: &mut Vec<u8>) {
        self.sync_flags(wanted, is_mouse_allowed, out);
        sync_kitty(&mut self.kitty_flags, &wanted.kitty_flags, out);
    }

    pub fn sync_flags(&mut self, wanted: &InputModes, is_mouse_allowed: bool, out: &mut Vec<u8>) {
        let mouse = match is_mouse_allowed {
            true => wanted.mouse_modes.clone(),
            false => BTreeSet::new(),
        };
        sync_flag(&mut self.win32_input, wanted.win32_input, 9001, out);
        sync_flag(&mut self.focus, wanted.focus, 1004, out);
        sync_flag(
            &mut self.bracketed_paste,
            wanted.bracketed_paste,
            2004,
            out,
        );
        sync_mouse(&mut self.mouse_modes, &mouse, out);
    }

    pub fn turn_off(&mut self, out: &mut Vec<u8>) {
        self.sync(&InputModes::default(), false, out);
    }
}

fn sync_flag(mirrored: &mut bool, wanted: bool, mode: u16, out: &mut Vec<u8>) {
    if *mirrored == wanted {
        return;
    }
    let suffix = if wanted { 'h' } else { 'l' };
    out.extend_from_slice(format!("\x1b[?{mode}{suffix}").as_bytes());
    *mirrored = wanted;
}

fn sync_mouse(mirrored: &mut BTreeSet<u16>, wanted: &BTreeSet<u16>, out: &mut Vec<u8>) {
    for mode in mirrored.difference(wanted) {
        out.extend_from_slice(format!("\x1b[?{mode}l").as_bytes());
    }
    for mode in wanted.difference(mirrored) {
        out.extend_from_slice(format!("\x1b[?{mode}h").as_bytes());
    }
    *mirrored = wanted.clone();
}

pub fn sync_kitty(mirrored: &mut Vec<u32>, wanted: &[u32], out: &mut Vec<u8>) {
    if mirrored.as_slice() == wanted {
        return;
    }
    for _ in mirrored.iter() {
        out.extend_from_slice(b"\x1b[<u");
    }
    for flags in wanted {
        out.extend_from_slice(format!("\x1b[>{flags}u").as_bytes());
    }
    *mirrored = wanted.to_vec();
}
