use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

static SAVED_INPUT_MODE: Mutex<Option<saved::InputMode>> = Mutex::new(None);

pub struct RawInputGuard;

impl Drop for RawInputGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        restore_saved_input_mode();
    }
}

pub fn restore_saved_input_mode() {
    let Ok(mut slot) = SAVED_INPUT_MODE.try_lock() else {
        return;
    };
    if let Some(mode) = slot.take() {
        saved::restore(mode);
    }
}

fn remember_input_mode() {
    let Ok(mut slot) = SAVED_INPUT_MODE.lock() else {
        return;
    };
    *slot = saved::capture();
}

pub fn enter_raw_input() -> io::Result<RawInputGuard> {
    remember_input_mode();
    if let Err(error) = enable_raw_mode() {
        restore_saved_input_mode();
        return Err(error);
    }
    let guard = RawInputGuard;
    allow_terminal_input_sequences()?;
    Ok(guard)
}

#[cfg(windows)]
mod saved {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::System::Console::{GetConsoleMode, SetConsoleMode};

    use super::console::open_console_input;

    pub type InputMode = u32;

    pub fn capture() -> Option<InputMode> {
        let input = open_console_input().ok()?;
        let mut mode = 0u32;
        let is_read = unsafe { GetConsoleMode(input.as_raw_handle(), &mut mode) } != 0;
        is_read.then_some(mode)
    }

    pub fn restore(mode: InputMode) {
        let Ok(input) = open_console_input() else {
            return;
        };
        unsafe { SetConsoleMode(input.as_raw_handle(), mode) };
    }
}

#[cfg(unix)]
mod saved {
    pub type InputMode = libc::termios;

    pub fn capture() -> Option<InputMode> {
        let mut mode: libc::termios = unsafe { std::mem::zeroed() };
        let is_read = unsafe { libc::tcgetattr(0, &mut mode) } == 0;
        is_read.then_some(mode)
    }

    pub fn restore(mode: InputMode) {
        unsafe { libc::tcsetattr(0, libc::TCSANOW, &mode) };
    }
}

#[cfg(windows)]
mod console {
    use std::cell::Cell;
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::sync::atomic::AtomicBool;

    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_INPUT, FlushConsoleInputBuffer, GetConsoleMode, INPUT_RECORD,
        INPUT_RECORD_0, KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, ReadConsoleW,
        SetConsoleMode, WriteConsoleInputW,
    };

    thread_local! {
        static PENDING_HIGH_SURROGATE: Cell<Option<u16>> = const { Cell::new(None) };
    }

    pub fn open_console_input() -> io::Result<File> {
        OpenOptions::new().read(true).write(true).open("CONIN$")
    }

    pub fn allow_terminal_input_sequences() -> io::Result<()> {
        let input = open_console_input()?;
        let handle = input.as_raw_handle();
        let mut mode = 0u32;
        if unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if unsafe { SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_INPUT) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn decode_utf16(units: &[u16], pending: &mut Option<u16>) -> Vec<u8> {
        let mut joined: Vec<u16> = pending.take().into_iter().collect();
        joined.extend_from_slice(units);
        if joined
            .last()
            .is_some_and(|unit| (0xD800..0xDC00).contains(unit))
        {
            *pending = joined.pop();
        }
        String::from_utf16_lossy(&joined).into_bytes()
    }

    pub fn read_input(buf: &mut [u8], _is_stopping: &AtomicBool) -> io::Result<usize> {
        let input = open_console_input()?;
        let mut units = vec![0u16; (buf.len() / 3).clamp(1, 1024)];
        loop {
            let mut count = 0u32;
            let read = unsafe {
                ReadConsoleW(
                    input.as_raw_handle(),
                    units.as_mut_ptr().cast(),
                    units.len() as u32,
                    &mut count,
                    std::ptr::null(),
                )
            };
            if read == 0 {
                return Err(io::Error::last_os_error());
            }
            let bytes = PENDING_HIGH_SURROGATE.with(|pending| {
                let mut slot = pending.get();
                let decoded = decode_utf16(&units[..count as usize], &mut slot);
                pending.set(slot);
                decoded
            });
            if bytes.is_empty() {
                continue;
            }
            buf[..bytes.len()].copy_from_slice(&bytes);
            return Ok(bytes.len());
        }
    }

    pub fn discard_console_input() {
        let Ok(input) = open_console_input() else {
            return;
        };
        unsafe { FlushConsoleInputBuffer(input.as_raw_handle()) };
    }

    pub fn wake_blocked_reader() {
        let Ok(input) = open_console_input() else {
            return;
        };
        let key = KEY_EVENT_RECORD {
            bKeyDown: 1,
            wRepeatCount: 1,
            uChar: KEY_EVENT_RECORD_0 {
                UnicodeChar: u16::from(b' '),
            },
            ..Default::default()
        };
        let record = INPUT_RECORD {
            EventType: KEY_EVENT as u16,
            Event: INPUT_RECORD_0 { KeyEvent: key },
        };
        let mut written = 0u32;
        unsafe { WriteConsoleInputW(input.as_raw_handle(), &record, 1, &mut written) };
    }
}

#[cfg(windows)]
pub use console::{decode_utf16, discard_console_input, read_input, wake_blocked_reader};

#[cfg(windows)]
use console::allow_terminal_input_sequences;

#[cfg(unix)]
fn allow_terminal_input_sequences() -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
pub fn read_input(buf: &mut [u8], is_stopping: &AtomicBool) -> io::Result<usize> {
    loop {
        if is_stopping.load(Ordering::SeqCst) {
            return Ok(0);
        }
        let mut poll = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut poll, 1, 50) };
        if ready < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
        if ready <= 0 || is_stopping.load(Ordering::SeqCst) {
            continue;
        }
        let count = unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) };
        if count >= 0 {
            return Ok(count as usize);
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
    }
}

#[cfg(unix)]
pub fn discard_console_input() {}

pub type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct InputForwarder {
    is_stopping: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

fn forward_bytes(writer: &SharedWriter, bytes: &[u8]) -> io::Result<()> {
    let mut writer = writer
        .lock()
        .map_err(|_| io::Error::other("writer poisoned"))?;
    writer.write_all(bytes)?;
    writer.flush()
}

fn forward_until_stopped(writer: SharedWriter, is_stopping: Arc<AtomicBool>) {
    let mut buf = [0u8; 4096];
    while !is_stopping.load(Ordering::SeqCst) {
        let Ok(count) = read_input(&mut buf, &is_stopping) else {
            return;
        };
        if count == 0 || is_stopping.load(Ordering::SeqCst) {
            return;
        }
        if forward_bytes(&writer, &buf[..count]).is_err() {
            return;
        }
    }
}

impl InputForwarder {
    pub fn start(writer: SharedWriter) -> InputForwarder {
        let is_stopping = Arc::new(AtomicBool::new(false));
        let flag = is_stopping.clone();
        let thread = thread::spawn(move || forward_until_stopped(writer, flag));
        InputForwarder {
            is_stopping,
            thread,
        }
    }

    pub fn stop(self) {
        self.is_stopping.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        if !self.thread.is_finished() {
            wake_blocked_reader();
        }
        let deadline = Instant::now() + Duration::from_millis(300);
        while !self.thread.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        discard_console_input();
    }
}
