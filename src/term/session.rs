use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};
use std::time::Instant;

use crossterm::cursor::Hide;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use crossterm::{execute, queue};

use super::{Caps, ColorMode};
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
    layer: Option<SkinLayer>,
    pending: Vec<u8>,
}

impl Session {
    pub fn open(caps: Caps) -> io::Result<Session> {
        let out = BufWriter::new(open_console_device()?);
        MOUSE_ENABLED.store(caps.mouse, Ordering::SeqCst);
        HOOK_INSTALLED.call_once(|| install_panic_hook(restore_device));
        enable_raw_mode()?;
        let mut session = Session {
            out,
            caps,
            layer: None,
            pending: Vec::new(),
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
        (cols as usize, rows as usize)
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
        self.send(build_rows_bytes(rows, 0, top).as_bytes());
        report_first_frame();
    }

    pub fn queue_rows(&mut self, rows: &[String], top: usize) {
        self.pending
            .extend_from_slice(build_rows_bytes(rows, 0, top).as_bytes());
    }

    pub fn draw_block(&mut self, rows: &[String], left: usize, top: usize) {
        self.send(build_rows_bytes(rows, left, top).as_bytes());
    }

    pub fn clear(&mut self) {
        self.pending.extend_from_slice(b"\x1b[2J\x1b[H");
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
