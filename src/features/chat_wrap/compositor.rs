use std::collections::BTreeSet;

use super::look::{ChatLook, build_backdrop, build_padding_sequence};
use super::render::{Frame, paint_frame, write_frame_diff, write_plain_line};
use super::screen::{ChatScreen, ScreenCell};
use super::sniff::OutputSniffer;
use crate::color::Rgb;

const CLEAR_SCROLLBACK: &[u8] = b"\x1b[3J";

pub struct Output {
    pub to_terminal: Vec<u8>,
    pub to_child: Vec<u8>,
}

#[derive(Default)]
struct MirroredModes {
    win32_input: bool,
    focus: bool,
    bracketed_paste: bool,
    mouse_modes: BTreeSet<u16>,
    kitty_flags: Vec<u32>,
    inactive_kitty_flags: Vec<u32>,
    is_alt_screen: bool,
}

pub struct Compositor {
    look: ChatLook,
    screen: ChatScreen,
    sniffer: OutputSniffer,
    backdrop: Vec<Rgb>,
    previous: Option<Frame>,
    mirrored: MirroredModes,
}

impl Compositor {
    pub fn new(look: ChatLook, cols: u16, rows: u16) -> Compositor {
        let mut screen = ChatScreen::new(cols, rows);
        screen.set_query_colors(look.foreground, look.base, look.palette);
        let (cols, rows) = screen.size();
        let backdrop = build_backdrop(&look, cols, rows);
        Compositor {
            look,
            screen,
            sniffer: OutputSniffer::new(),
            backdrop,
            previous: None,
            mirrored: MirroredModes::default(),
        }
    }

    pub fn build_edge_color(&self) -> String {
        let (cols, rows) = self.screen.size();
        build_padding_sequence(&self.backdrop, cols, rows)
    }

    pub fn start(&mut self) -> Vec<u8> {
        let (_, rows) = self.screen.size();
        let padding = self.build_edge_color();
        let mut out = format!("{padding}\x1b[{rows};1H").into_bytes();
        out.extend(std::iter::repeat_n(b'\n', usize::from(rows)));
        out.extend_from_slice(b"\x1b[1;1H");
        self.previous = None;
        out
    }

    pub fn on_output(&mut self, bytes: &[u8]) -> Output {
        let (cleared, passed): (Vec<_>, Vec<_>) = self
            .sniffer
            .scan(bytes)
            .into_iter()
            .partition(|sequence| sequence == CLEAR_SCROLLBACK);
        let mut to_terminal: Vec<u8> = passed.concat();
        self.screen.feed(bytes);
        let to_child = self.screen.take_replies();
        let is_alt = self.screen.is_alt_screen();
        if self.mirrored.is_alt_screen && !is_alt {
            self.sync_input_modes(false, &mut to_terminal);
            self.leave_alt_mirror(&mut to_terminal);
        }
        self.emit_history(&mut to_terminal);
        to_terminal.extend(cleared.concat());
        if is_alt && !self.mirrored.is_alt_screen {
            to_terminal.extend_from_slice(b"\x1b[?1049h");
            self.mirrored.is_alt_screen = true;
            let main_flags = std::mem::take(&mut self.mirrored.kitty_flags);
            self.mirrored.inactive_kitty_flags = main_flags;
            self.previous = None;
        }
        self.sync_modes(is_alt, &mut to_terminal);
        Output {
            to_terminal,
            to_child,
        }
    }

    pub fn render(&mut self) -> Vec<u8> {
        let frame = paint_frame(&self.screen, &self.look, &self.backdrop);
        let cursor = self
            .screen
            .is_cursor_visible()
            .then(|| self.screen.cursor());
        let bytes = write_frame_diff(self.previous.as_ref(), &frame, cursor);
        self.previous = Some(frame);
        bytes
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.screen.resize(cols, rows);
        let (cols, rows) = self.screen.size();
        self.backdrop = build_backdrop(&self.look, cols, rows);
        self.previous = None;
    }

    pub fn finish(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        self.sync_modes_off(&mut out);
        if self.mirrored.is_alt_screen {
            self.leave_alt_mirror(&mut out);
            sync_kitty(&mut self.mirrored.kitty_flags, &[], &mut out);
        }
        let (_, rows) = self.screen.size();
        out.extend_from_slice(format!("\x1b]111\x1b\\\x1b[0m\x1b[?25h\x1b[{rows};1H").as_bytes());
        out
    }

    fn emit_history(&mut self, out: &mut Vec<u8>) {
        let lines = self.screen.take_scrolled_out();
        if lines.is_empty() {
            return;
        }
        let (_, rows) = self.screen.size();
        out.extend_from_slice(b"\x1b[?2026h");
        for chunk in lines.chunks(usize::from(rows)) {
            self.push_history_chunk(chunk, rows, out);
        }
        self.previous = None;
        let frame = self.render();
        out.extend(frame);
    }

    fn leave_alt_mirror(&mut self, out: &mut Vec<u8>) {
        sync_kitty(&mut self.mirrored.kitty_flags, &[], out);
        out.extend_from_slice(b"\x1b[?1049l");
        self.mirrored.is_alt_screen = false;
        self.mirrored.kitty_flags = std::mem::take(&mut self.mirrored.inactive_kitty_flags);
        self.previous = None;
    }

    fn push_history_chunk(&self, chunk: &[Vec<ScreenCell>], rows: u16, out: &mut Vec<u8>) {
        for (index, line) in chunk.iter().enumerate() {
            out.extend_from_slice(format!("\x1b[{};1H", index + 1).as_bytes());
            out.extend(write_plain_line(line, &self.look));
        }
        out.extend_from_slice(format!("\x1b[{rows};1H").as_bytes());
        out.extend(std::iter::repeat_n(b'\n', chunk.len()));
    }

    fn sync_modes(&mut self, is_alt: bool, out: &mut Vec<u8>) {
        self.sync_input_modes(is_alt, out);
        let wanted = self.sniffer.modes().kitty_flags.clone();
        sync_kitty(&mut self.mirrored.kitty_flags, &wanted, out);
    }

    fn sync_input_modes(&mut self, is_alt: bool, out: &mut Vec<u8>) {
        let wanted = self.sniffer.modes().clone();
        let mouse = match is_alt {
            true => wanted.mouse_modes,
            false => BTreeSet::new(),
        };
        let mirrored = &mut self.mirrored;
        sync_flag(&mut mirrored.win32_input, wanted.win32_input, 9001, out);
        sync_flag(&mut mirrored.focus, wanted.focus, 1004, out);
        sync_flag(
            &mut mirrored.bracketed_paste,
            wanted.bracketed_paste,
            2004,
            out,
        );
        sync_mouse(&mut mirrored.mouse_modes, &mouse, out);
    }

    fn sync_modes_off(&mut self, out: &mut Vec<u8>) {
        let mirrored = &mut self.mirrored;
        sync_flag(&mut mirrored.win32_input, false, 9001, out);
        sync_flag(&mut mirrored.focus, false, 1004, out);
        sync_flag(&mut mirrored.bracketed_paste, false, 2004, out);
        sync_mouse(&mut mirrored.mouse_modes, &BTreeSet::new(), out);
        sync_kitty(&mut mirrored.kitty_flags, &[], out);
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

fn sync_kitty(mirrored: &mut Vec<u32>, wanted: &[u32], out: &mut Vec<u8>) {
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
