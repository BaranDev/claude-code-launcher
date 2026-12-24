use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};
use std::time::Instant;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use crossterm::{execute, queue};

use super::clicks::{forget_rows, remember_rows};
use super::input::{count_bar_rows, reserve_bar_row};
use super::{Caps, ColorMode};
use crate::canvas::Canvas;
use crate::features::chat_wrap::layer::SkinLayer;
use crate::features::chat_wrap::look::build_chat_look;
use crate::skin::Skin;

static MOUSE_ENABLED: AtomicBool = AtomicBool::new(false);
static HOOK_INSTALLED: Once = Once::new();
static START: OnceLock<Instant> = OnceLock::new();
static FIRST_FRAME_REPORTED: AtomicBool = AtomicBool::new(false);

pub fn start_clock() {
    START.get_or_init(Instant::now);
}

fn report_first_frame() {
    if FIRST_FRAME_REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(start) = START.get() else {
        return;
    };
    if std::env::var_os("CLAUDE_LAUNCHER_TRACE").is_some() {
        eprintln!(
            "claude-launcher-trace first-frame-us={}",
            start.elapsed().as_micros()
        );
    }
}

pub struct Session {
    out: BufWriter<File>,
    pub caps: Caps,
    pub backdrop: Vec<String>,
    layer: Option<SkinLayer>,
    pending: Vec<u8>,
    bar: String,
    window_signals: String,
}

impl Session {
    pub fn open(caps: Caps) -> io::Result<Session> {
        let out = BufWriter::new(open_console_device()?);
        MOUSE_ENABLED.store(caps.mouse, Ordering::SeqCst);
        reserve_bar_row(false);
        HOOK_INSTALLED.call_once(|| install_panic_hook(restore_device));
        enable_raw_mode()?;
        let mut session = Session {
            out,
            caps,
            backdrop: Vec::new(),
            layer: None,
            pending: Vec::new(),
            bar: String::new(),
            window_signals: String::new(),
        };
        if session.caps.mouse {
            execute!(session.out, EnableMouseCapture)?;
        }
        execute!(session.out, Hide)?;
        write!(session.out, "\x1b]2;Claude Launcher\x07")?;
        Ok(session)
    }

    pub fn size(&self) -> (usize, usize) {
        let (cols, rows) = crossterm::terminal::size().unwrap_or((120, 30));
        (
            cols as usize,
            rows.saturating_sub(count_bar_rows()) as usize,
        )
    }

    pub fn width(&self) -> usize {
        self.size().0
    }

    pub fn show_bar(&mut self, bar: String) {
        reserve_bar_row(true);
        if bar == self.bar {
            return;
        }
        self.bar = bar;
        let bytes = self.build_bar_bytes();
        self.send(bytes.as_bytes());
    }

    pub fn hide_bar(&mut self) {
        reserve_bar_row(false);
        self.bar.clear();
    }

    fn build_bar_bytes(&self) -> String {
        match self.bar.is_empty() {
            true => String::new(),
            false => format!("\x1b[1;1H{}", self.bar),
        }
    }

    pub fn write_signals(&mut self, signals: &[u8]) {
        let _ = self.out.write_all(signals);
        let _ = self.out.flush();
    }

    pub fn show_window_signals(&mut self, signals: String) {
        if signals == self.window_signals {
            return;
        }
        self.write_signals(signals.as_bytes());
        self.window_signals = signals;
    }

    pub fn pause(&mut self) {
        if self.caps.mouse {
            let _ = execute!(self.out, DisableMouseCapture);
        }
        let _ = execute!(self.out, Show);
        let _ = disable_raw_mode();
    }

    pub fn resume(&mut self) {
        let _ = enable_raw_mode();
        if self.caps.mouse {
            let _ = execute!(self.out, EnableMouseCapture);
        }
        let _ = execute!(self.out, Hide);
        self.window_signals.clear();
    }

    pub fn show_skin(&mut self, skin: &Skin) {
        if self.caps.colors != ColorMode::TrueColor {
            return;
        }
        let look = build_chat_look(skin);
        let (cols, rows) = crossterm::terminal::size().unwrap_or((120, 30));
        match self.layer.as_mut() {
            Some(layer) => layer.set_look(look),
            None => self.layer = Some(SkinLayer::new(look, cols, rows)),
        }
    }

    pub fn draw_rows(&mut self, rows: &[String], top: usize) {
        self.draw_block(rows, 0, top);
        report_first_frame();
    }

    pub fn queue_rows(&mut self, rows: &[String], top: usize) {
        self.queue_block(rows, 0, top);
    }

    pub fn queue_block(&mut self, rows: &[String], left: usize, top: usize) {
        remember_rows(rows, left, top);
        self.pending
            .extend_from_slice(build_rows_bytes(rows, left, top).as_bytes());
    }

    pub fn show_queued(&mut self) {
        self.send(&[]);
        report_first_frame();
    }

    pub fn draw_block(&mut self, rows: &[String], left: usize, top: usize) {
        self.queue_block(rows, left, top);
        self.send(&[]);
    }

    pub fn clear(&mut self) {
        forget_rows();
        let bar = self.build_bar_bytes();
        self.pending.extend_from_slice(b"\x1b[2J\x1b[H");
        self.pending.extend_from_slice(bar.as_bytes());
    }

    pub fn melt_edges(&self, canvas: &mut Canvas) {
        if let Some(layer) = &self.layer {
            canvas.melt_edges(layer.read_edge_color());
        }
    }

    pub fn keep_edge_color(&mut self) {
        let Some(layer) = self.layer.as_mut() else {
            return;
        };
        let edge = layer.take_due_edge_color();
        if edge.is_empty() {
            return;
        }
        let _ = self.out.write_all(edge.as_bytes());
        let _ = self.out.flush();
    }

    fn send(&mut self, fresh: &[u8]) {
        let size = crossterm::terminal::size().unwrap_or((120, 30));
        let mut bytes = std::mem::take(&mut self.pending);
        bytes.extend_from_slice(fresh);
        let painted = match self.layer.as_mut() {
            Some(layer) => layer.paint(&bytes, size),
            None => bytes,
        };
        let _ = self.out.write_all(&painted);
        let _ = self.out.flush();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        restore_terminal(&mut self.out, self.caps.mouse);
    }
}

fn build_rows_bytes(rows: &[String], left: usize, top: usize) -> String {
    let top = top + usize::from(count_bar_rows());
    rows.iter()
        .enumerate()
        .map(|(offset, row)| format!("\x1b[{};{}H{}", top + offset + 1, left + 1, row))
        .collect()
}

pub fn open_console_device() -> io::Result<File> {
    let path = if cfg!(windows) { "CONOUT$" } else { "/dev/tty" };
    OpenOptions::new().write(true).open(path)
}

pub fn write_to_console(bytes: &[u8]) {
    let Ok(mut device) = open_console_device() else {
        return;
    };
    let _ = device.write_all(bytes);
}

fn restore_device() {
    let Ok(device) = open_console_device() else {
        return;
    };
    let mut out = BufWriter::new(device);
    restore_terminal(&mut out, MOUSE_ENABLED.load(Ordering::SeqCst));
}

pub fn restore_terminal(out: &mut impl Write, mouse_enabled: bool) {
    if mouse_enabled {
        let _ = queue!(out, DisableMouseCapture);
    }
    let _ = out.write_all(b"\x1b]111\x1b\\\x1b]2;\x07\x1b[?25h\x1b[0m\x1b[2J\x1b[H");
    let _ = out.flush();
    let _ = disable_raw_mode();
}

pub fn install_panic_hook(restore: impl Fn() + Send + Sync + 'static) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    static RESTORED: AtomicBool = AtomicBool::new(false);

    #[test]
    fn restore_runs_on_panic() {
        let previous_ran = std::sync::Arc::new(AtomicBool::new(false));
        let seen = previous_ran.clone();
        std::panic::set_hook(Box::new(move |_| seen.store(true, Ordering::SeqCst)));
        install_panic_hook(|| RESTORED.store(true, Ordering::SeqCst));
        let _ = std::panic::catch_unwind(|| panic!("boom"));
        let _ = std::panic::take_hook();
        assert!(RESTORED.load(Ordering::SeqCst));
        assert!(previous_ran.load(Ordering::SeqCst));
    }

    #[test]
    fn restore_writes_cursor_colors_and_clear_and_is_repeatable() {
        let mut first = Vec::new();
        restore_terminal(&mut first, false);
        let text = String::from_utf8_lossy(&first).to_string();
        assert!(text.contains("\x1b[?25h"));
        assert!(text.contains("\x1b[0m"));
        assert!(text.contains("\x1b[2J"));
        assert!(text.contains("\x1b]111\x1b\\"));
        assert!(text.contains("\x1b]2;\x07"));
        let mut second = Vec::new();
        restore_terminal(&mut second, false);
        assert_eq!(first, second);
    }
}
