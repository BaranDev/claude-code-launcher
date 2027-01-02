use std::collections::BTreeSet;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputModes {
    pub win32_input: bool,
    pub focus: bool,
    pub bracketed_paste: bool,
    pub mouse_modes: BTreeSet<u16>,
    pub kitty_flags: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Ground,
    Escape,
    Csi,
    Osc,
    OscEscape,
}

pub struct OutputSniffer {
    state: State,
    csi: Vec<u8>,
    osc: Vec<u8>,
    osc_overflowed: bool,
    modes: InputModes,
}

impl Default for OutputSniffer {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputSniffer {
    pub fn new() -> OutputSniffer {
        OutputSniffer {
            state: State::Ground,
            csi: Vec::new(),
            osc: Vec::new(),
            osc_overflowed: false,
            modes: InputModes::default(),
        }
    }

    pub fn modes(&self) -> &InputModes {
        &self.modes
    }

    pub fn scan(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut found = Vec::new();
        for &byte in bytes {
            self.step(byte, &mut found);
        }
        found
    }

    fn step(&mut self, byte: u8, found: &mut Vec<Vec<u8>>) {
        match self.state {
            State::Ground => self.step_ground(byte, found),
            State::Escape => self.step_escape(byte),
            State::Csi => self.step_csi(byte, found),
            State::Osc => self.step_osc(byte, found),
            State::OscEscape => self.step_osc_escape(byte, found),
        }
    }

    fn step_ground(&mut self, byte: u8, found: &mut Vec<Vec<u8>>) {
        if byte == ESC {
            self.state = State::Escape;
        }
        if byte == BEL {
            found.push(vec![BEL]);
        }
    }

    fn step_escape(&mut self, byte: u8) {
        self.state = match byte {
            b'[' => State::Csi,
            b']' => State::Osc,
            ESC => State::Escape,
            _ => State::Ground,
        };
        if self.state == State::Csi {
            self.csi.clear();
        }
        if self.state == State::Osc {
            self.start_osc();
        }
    }

    fn start_osc(&mut self) {
        self.osc.clear();
        self.osc.extend_from_slice(&[ESC, b']']);
        self.osc_overflowed = false;
    }

    fn step_csi(&mut self, byte: u8, found: &mut Vec<Vec<u8>>) {
        if byte == ESC {
            self.state = State::Escape;
            return;
        }
        if is_csi_final(byte) {
            self.state = State::Ground;
            self.apply_csi(byte, found);
            return;
        }
        if self.csi.len() >= 256 {
            self.state = State::Ground;
            return;
        }
        self.csi.push(byte);
    }

    fn step_osc(&mut self, byte: u8, found: &mut Vec<Vec<u8>>) {
        if byte == ESC {
            self.state = State::OscEscape;
            return;
        }
        self.push_osc_byte(byte);
        if byte == BEL {
            self.finish_osc(found);
        }
    }

    fn step_osc_escape(&mut self, byte: u8, found: &mut Vec<Vec<u8>>) {
        if byte == b'\\' {
            self.push_osc_byte(ESC);
            self.push_osc_byte(byte);
            self.finish_osc(found);
            return;
        }
        self.osc.clear();
        self.state = State::Escape;
        self.step_escape(byte);
    }

    fn push_osc_byte(&mut self, byte: u8) {
        let limit = match self.osc.starts_with(b"\x1b]52;") {
            true => 8 * 1024 * 1024,
            false => 64 * 1024,
        };
        if self.osc.len() >= limit {
            self.osc_overflowed = true;
            return;
        }
        self.osc.push(byte);
    }

    fn finish_osc(&mut self, found: &mut Vec<Vec<u8>>) {
        self.state = State::Ground;
        let sequence = std::mem::take(&mut self.osc);
        if self.osc_overflowed || !is_pass_through_osc(&sequence) {
            return;
        }
        found.push(sequence);
    }

    fn apply_csi(&mut self, final_byte: u8, found: &mut Vec<Vec<u8>>) {
        let body = std::mem::take(&mut self.csi);
        let Some((&prefix, params)) = body.split_first() else {
            return;
        };
        match (prefix, final_byte) {
            (b'?', b'h') => self.apply_private_modes(params, true),
            (b'?', b'l') => self.apply_private_modes(params, false),
            (b'>', b'u') => self.push_kitty(params),
            (b'<', b'u') => self.pop_kitty(params),
            (b'=', b'u') => self.set_kitty(params),
            (b'3', b'J') if params.is_empty() => found.push(b"\x1b[3J".to_vec()),
            _ => {}
        }
    }

    fn apply_private_modes(&mut self, params: &[u8], is_enabled: bool) {
        for mode in parse_numbers(params).into_iter().flatten() {
            self.apply_private_mode(mode, is_enabled);
        }
    }

    fn apply_private_mode(&mut self, mode: u32, is_enabled: bool) {
        let Ok(mode) = u16::try_from(mode) else {
            return;
        };
        match mode {
            9001 => self.modes.win32_input = is_enabled,
            1004 => self.modes.focus = is_enabled,
            2004 => self.modes.bracketed_paste = is_enabled,
            _ if [1000, 1002, 1003, 1005, 1006, 1015].contains(&mode) => {
                self.set_mouse_mode(mode, is_enabled)
            }
            _ => {}
        }
    }

    fn set_mouse_mode(&mut self, mode: u16, is_enabled: bool) {
        if is_enabled {
            self.modes.mouse_modes.insert(mode);
            return;
        }
        self.modes.mouse_modes.remove(&mode);
    }

    fn push_kitty(&mut self, params: &[u8]) {
        let flags = first_number(params).unwrap_or(0);
        self.modes.kitty_flags.push(flags);
    }

    fn pop_kitty(&mut self, params: &[u8]) {
        let count = first_number(params).unwrap_or(1) as usize;
        let keep = self.modes.kitty_flags.len().saturating_sub(count);
        self.modes.kitty_flags.truncate(keep);
    }

    fn set_kitty(&mut self, params: &[u8]) {
        let numbers = parse_numbers(params);
        let flags = numbers.first().copied().flatten().unwrap_or(0);
        let how = numbers.get(1).copied().flatten().unwrap_or(1);
        let current = self.modes.kitty_flags.last().copied().unwrap_or(0);
        let updated = match how {
            2 => current | flags,
            3 => current & !flags,
            _ => flags,
        };
        match self.modes.kitty_flags.last_mut() {
            Some(top) => *top = updated,
            None => self.modes.kitty_flags.push(updated),
        }
    }
}

fn is_csi_final(byte: u8) -> bool {
    (0x40..=0x7e).contains(&byte)
}

fn is_pass_through_osc(sequence: &[u8]) -> bool {
    let body = &sequence[2..];
    let number = body.split(|&byte| byte == b';' || byte == BEL || byte == ESC);
    let number = number.into_iter().next().unwrap_or(&[]);
    [&b"0"[..], b"2", b"9", b"52"].contains(&number)
}

fn parse_numbers(params: &[u8]) -> Vec<Option<u32>> {
    params
        .split(|&byte| byte == b';')
        .map(|part| std::str::from_utf8(part).ok()?.parse().ok())
        .collect()
}

fn first_number(params: &[u8]) -> Option<u32> {
    parse_numbers(params).first().copied().flatten()
}
