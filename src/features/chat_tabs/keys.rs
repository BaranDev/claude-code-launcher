use std::time::{Duration, Instant};

use crate::ui::Rect;

const ESC: u8 = 0x1b;
const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabCommand {
    ShowHome,
    Show(usize),
    ShowList,
    ShowPrevious,
    ShowNext,
    ShowNextWaiting,
    Close,
    Quit,
    ToggleSplit,
    FocusNextPane,
    SaveTabs,
    AnswerSwitch,
    WaitForKey,
    Cancel,
    SendStarterKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Pass(Vec<u8>),
    Mouse(MouseReport),
    Command(TabCommand),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseReport {
    pub button: u32,
    pub col: u16,
    pub row: u16,
    pub is_press: bool,
}

impl MouseReport {
    pub fn find_cell(&self) -> (usize, usize) {
        (
            usize::from(self.col.max(1)) - 1,
            usize::from(self.row.max(1)) - 1,
        )
    }

    pub fn move_into(self, pane: Rect) -> MouseReport {
        let (col, row) = self.find_cell();
        let fit = |at: usize, start: usize, length: usize| {
            at.saturating_sub(start).min(length.saturating_sub(1)) as u16 + 1
        };
        MouseReport {
            col: fit(col, pane.x, pane.w),
            row: fit(row, pane.y, pane.h),
            ..self
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let suffix = if self.is_press { 'M' } else { 'm' };
        format!("\x1b[<{};{};{}{suffix}", self.button, self.col, self.row).into_bytes()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKey {
    Char(char),
    Starter,
    Left,
    Right,
    Escape,
    Modifier,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyPress {
    key: TabKey,
    has_only_alt: bool,
    has_no_modifier: bool,
    is_release: bool,
}

pub fn pick_direct_command(key: TabKey) -> Option<TabCommand> {
    let TabKey::Char(letter) = key else {
        return None;
    };
    match letter.to_digit(10)? {
        0 => Some(TabCommand::ShowHome),
        number => Some(TabCommand::Show(number as usize - 1)),
    }
}

pub fn pick_command_after_starter(key: TabKey) -> Option<TabCommand> {
    let key = match key {
        TabKey::Char(letter) => TabKey::Char(letter.to_ascii_lowercase()),
        other => other,
    };
    match key {
        TabKey::Modifier => None,
        TabKey::Starter => Some(TabCommand::SendStarterKey),
        TabKey::Left => Some(TabCommand::ShowPrevious),
        TabKey::Right => Some(TabCommand::ShowNext),
        TabKey::Char('h') => Some(TabCommand::ShowHome),
        TabKey::Char('n') => Some(TabCommand::ShowNextWaiting),
        TabKey::Char('l') => Some(TabCommand::ShowList),
        TabKey::Char('x') => Some(TabCommand::Close),
        TabKey::Char('q') => Some(TabCommand::Quit),
        TabKey::Char('s') => Some(TabCommand::ToggleSplit),
        TabKey::Char('o') => Some(TabCommand::FocusNextPane),
        TabKey::Char('a') => Some(TabCommand::SaveTabs),
        TabKey::Char('c') => Some(TabCommand::AnswerSwitch),
        TabKey::Char(_) => Some(pick_direct_command(key).unwrap_or(TabCommand::Cancel)),
        TabKey::Escape | TabKey::Other => Some(TabCommand::Cancel),
    }
}

#[derive(Default)]
pub struct KeyFilter {
    pending: Vec<u8>,
    unwrapped: Vec<u8>,
    wrapped_units: Vec<u16>,
    is_paste_wrapped: bool,
    waiting_since: Option<Instant>,
    is_pasting: bool,
    is_after_starter: bool,
    swallowed: Vec<TabKey>,
}

impl KeyFilter {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Piece> {
        self.pending.extend_from_slice(bytes);
        let mut pieces = Vec::new();
        while let Some(length) =
            self.find_token_length(&self.pending, self.is_pasting && !self.is_paste_wrapped)
        {
            let token: Vec<u8> = self.pending.drain(..length).collect();
            match read_wrapped_letter(&token) {
                Some(unit) => self.unwrap_letter(unit, &mut pieces),
                None => self.sort_token(token, &mut pieces),
            }
        }
        let is_waiting = !self.pending.is_empty() || !self.unwrapped.is_empty();
        self.waiting_since = is_waiting.then(Instant::now);
        pieces
    }

    fn unwrap_letter(&mut self, unit: u16, pieces: &mut Vec<Piece>) {
        self.wrapped_units.push(unit);
        if (0xd800..0xdc00).contains(&unit) {
            return;
        }
        let text = String::from_utf16_lossy(&std::mem::take(&mut self.wrapped_units));
        self.unwrapped.extend_from_slice(text.as_bytes());
        while let Some(length) = self.find_token_length(&self.unwrapped, self.is_pasting) {
            let token: Vec<u8> = self.unwrapped.drain(..length).collect();
            self.is_paste_wrapped |= token == PASTE_START;
            self.sort_token(token, pieces);
            self.is_paste_wrapped &= self.is_pasting;
        }
    }

    pub fn release_stale(&mut self) -> Vec<Piece> {
        let is_stale = self
            .waiting_since
            .is_some_and(|since| since.elapsed() >= Duration::from_millis(30));
        if !is_stale || self.is_pasting {
            return Vec::new();
        }
        self.waiting_since = None;
        let mut pieces = Vec::new();
        for token in [
            std::mem::take(&mut self.unwrapped),
            std::mem::take(&mut self.pending),
        ] {
            self.sort_token(token, &mut pieces);
        }
        pieces
    }

    pub fn is_after_starter(&self) -> bool {
        self.is_after_starter
    }

    pub fn forget_starter(&mut self) -> bool {
        std::mem::take(&mut self.is_after_starter)
    }

    fn find_token_length(&self, bytes: &[u8], is_pasting: bool) -> Option<usize> {
        let first = *bytes.first()?;
        if is_pasting {
            return Some(find_paste_length(bytes)).filter(|length| *length > 0);
        }
        if first == ESC {
            return find_escape_length(bytes);
        }
        if self.is_after_starter {
            return Some(count_char_bytes(first).min(bytes.len()));
        }
        Some(
            bytes
                .iter()
                .position(|&byte| byte == ESC)
                .unwrap_or(bytes.len()),
        )
    }

    fn sort_token(&mut self, token: Vec<u8>, pieces: &mut Vec<Piece>) {
        if self.is_pasting || token == PASTE_START {
            self.is_pasting = !token.ends_with(PASTE_END);
            push_passed(pieces, token);
            return;
        }
        if let Some(mouse) = read_mouse_report(&token) {
            pieces.push(Piece::Mouse(mouse));
            return;
        }
        let Some(press) = read_key_press(&token) else {
            push_passed(pieces, token);
            return;
        };
        if press.is_release {
            self.sort_release(press.key, token, pieces);
            return;
        }
        match self.find_command(press) {
            Some(command) => {
                self.swallowed.retain(|key| *key != press.key);
                self.swallowed.push(press.key);
                pieces.push(Piece::Command(command));
            }
            None if self.is_after_starter => {}
            None => push_passed(pieces, token),
        }
    }

    fn sort_release(&mut self, key: TabKey, token: Vec<u8>, pieces: &mut Vec<Piece>) {
        if let Some(index) = self.swallowed.iter().position(|each| *each == key) {
            self.swallowed.remove(index);
            return;
        }
        push_passed(pieces, token);
    }

    fn find_command(&mut self, press: KeyPress) -> Option<TabCommand> {
        if self.is_after_starter {
            let command = pick_command_after_starter(press.key)?;
            self.is_after_starter = false;
            return Some(command);
        }
        if press.key == TabKey::Starter && press.has_no_modifier {
            self.is_after_starter = true;
            return Some(TabCommand::WaitForKey);
        }
        pick_direct_command(press.key).filter(|_| press.has_only_alt)
    }
}

fn push_passed(pieces: &mut Vec<Piece>, token: Vec<u8>) {
    if token.is_empty() {
        return;
    }
    if let Some(Piece::Pass(bytes)) = pieces.last_mut() {
        bytes.extend(token);
        return;
    }
    pieces.push(Piece::Pass(token));
}

fn find_paste_length(bytes: &[u8]) -> usize {
    let end = bytes
        .windows(PASTE_END.len())
        .position(|part| part == PASTE_END);
    if let Some(at) = end {
        return at + PASTE_END.len();
    }
    let held = (1..PASTE_END.len())
        .rev()
        .find(|&count| bytes.ends_with(&PASTE_END[..count]))
        .unwrap_or(0);
    bytes.len() - held
}

fn count_char_bytes(first: u8) -> usize {
    match first {
        0xf0.. => 4,
        0xe0..=0xef => 3,
        0xc0..=0xdf => 2,
        _ => 1,
    }
}

fn find_escape_length(bytes: &[u8]) -> Option<usize> {
    match *bytes.get(1)? {
        b'[' => find_csi_length(bytes),
        b'O' => (bytes.len() >= 3).then_some(3),
        ESC => Some(1),
        first => Some((1 + count_char_bytes(first)).min(bytes.len())),
    }
}

fn find_csi_length(bytes: &[u8]) -> Option<usize> {
    if bytes.get(2) == Some(&b'M') {
        return (bytes.len() >= 6).then_some(6);
    }
    let final_at = bytes
        .iter()
        .skip(2)
        .position(|byte| (0x40..=0x7e).contains(byte))?;
    Some(final_at + 3)
}

fn read_wrapped_letter(token: &[u8]) -> Option<u16> {
    let body = token.strip_prefix(b"\x1b[0;")?.strip_suffix(b"_")?;
    let numbers: Vec<u16> = std::str::from_utf8(body)
        .ok()?
        .split(';')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    match numbers.as_slice() {
        [_, letter, 1, ..] if *letter > 0 => Some(*letter),
        _ => None,
    }
}

fn read_mouse_report(token: &[u8]) -> Option<MouseReport> {
    let body = token.strip_prefix(b"\x1b[<")?;
    let (last, numbers) = body.split_last()?;
    let text = std::str::from_utf8(numbers).ok()?;
    let mut parts = text.split(';');
    Some(MouseReport {
        button: parts.next()?.parse().ok()?,
        col: parts.next()?.parse().ok()?,
        row: parts.next()?.parse().ok()?,
        is_press: *last == b'M',
    })
}

fn read_key_press(token: &[u8]) -> Option<KeyPress> {
    let plain = |key| KeyPress {
        key,
        has_only_alt: false,
        has_no_modifier: true,
        is_release: false,
    };
    match token {
        [ESC] => Some(plain(TabKey::Escape)),
        [ESC, b'O', b'Q'] => Some(plain(TabKey::Starter)),
        [ESC, b'O', b'C'] => Some(plain(TabKey::Right)),
        [ESC, b'O', b'D'] => Some(plain(TabKey::Left)),
        [ESC, b'[', body @ .., last] => read_csi_key(std::str::from_utf8(body).ok()?, *last),
        [ESC, letter] if letter.is_ascii_graphic() => Some(KeyPress {
            has_only_alt: true,
            has_no_modifier: false,
            ..plain(TabKey::Char(char::from(*letter)))
        }),
        [first, ..] if *first != ESC => {
            let mut letters = std::str::from_utf8(token).ok()?.chars();
            let letter = letters.next()?;
            letters
                .next()
                .is_none()
                .then(|| plain(TabKey::Char(letter)))
        }
        _ => None,
    }
}

fn read_csi_key(body: &str, last: u8) -> Option<KeyPress> {
    if last == b'_' {
        return read_windows_key(body);
    }
    let mut params = body.split(';');
    let code: u32 = read_first_number(params.next().unwrap_or(""))?;
    let modifiers = params.next().unwrap_or("1");
    let key = match (last, code) {
        (b'~', 12) | (b'Q', _) => TabKey::Starter,
        (b'C', _) => TabKey::Right,
        (b'D', _) => TabKey::Left,
        (b'u', 27) => TabKey::Escape,
        (b'u', 57_441..=57_454) => TabKey::Modifier,
        (b'u', code) => TabKey::Char(char::from_u32(code)?),
        _ => return None,
    };
    let bits = read_first_number(modifiers)?.saturating_sub(1) & 0b111;
    Some(KeyPress {
        key,
        has_only_alt: bits == 0b010,
        has_no_modifier: bits == 0,
        is_release: modifiers.split(':').nth(1) == Some("3"),
    })
}

fn read_first_number(text: &str) -> Option<u32> {
    match text.split(':').next()? {
        "" => Some(1),
        digits => digits.parse().ok(),
    }
}

fn read_windows_key(body: &str) -> Option<KeyPress> {
    let numbers: Vec<u32> = body
        .split(';')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let read = |index: usize| numbers.get(index).copied().unwrap_or(0);
    let (code, letter, state) = (read(0), read(2), read(4));
    let key = match code {
        113 => TabKey::Starter,
        37 => TabKey::Left,
        39 => TabKey::Right,
        27 => TabKey::Escape,
        16..=18 | 20 | 91 | 92 | 144 => TabKey::Modifier,
        48..=57 => TabKey::Char(char::from_u32(code)?),
        96..=105 if state & 3 == 0 => TabKey::Char(char::from_digit(code - 96, 10)?),
        _ => char::from_u32(letter)
            .filter(|letter| *letter != '\0')
            .map_or(TabKey::Other, TabKey::Char),
    };
    let (has_alt, has_ctrl, has_shift) = (state & 3 != 0, state & 12 != 0, state & 16 != 0);
    Some(KeyPress {
        key,
        has_only_alt: has_alt && !has_ctrl && !has_shift,
        has_no_modifier: !has_alt && !has_ctrl && !has_shift,
        is_release: read(3) == 0,
    })
}
