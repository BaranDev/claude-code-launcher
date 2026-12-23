use super::look::{ChatLook, build_backdrop, build_edge_sequence};
use super::modes::{MirroredModes, sync_kitty};
use super::render::{Frame, paint_frame, write_frame_diff, write_plain_line};
use super::screen::{ChatScreen, ScreenCell};
use super::sniff::OutputSniffer;
use crate::color::{Rgb, average_edges};

const CLEAR_SCROLLBACK: &[u8] = b"\x1b[3J";

pub struct Output {
    pub to_terminal: Vec<u8>,
    pub to_child: Vec<u8>,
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
        let (cols, _) = self.screen.size();
        build_edge_sequence(average_edges(&self.backdrop, usize::from(cols)))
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
        self.mirrored.turn_off(&mut out);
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
        self.mirrored.sync(self.sniffer.modes(), is_alt, out);
    }

    fn sync_input_modes(&mut self, is_alt: bool, out: &mut Vec<u8>) {
        self.mirrored.sync_flags(self.sniffer.modes(), is_alt, out);
    }
}
