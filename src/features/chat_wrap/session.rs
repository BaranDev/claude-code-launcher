use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::terminal::{disable_raw_mode, size};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::compositor::Compositor;
use super::look::{ChatLook, EDGE_REPEAT, is_due};
use super::raw_input::{InputForwarder, SharedWriter, enter_raw_input, restore_saved_input_mode};
use crate::profiles::find_chosen_dir;
use crate::profiles::shared_setup::find_plugins_env;
use crate::term::ColorMode;
use crate::term::session::{open_console_device, write_to_console};

const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const PUMP_WAIT: Duration = Duration::from_millis(8);
const RESIZE_POLL: Duration = Duration::from_millis(100);
const EXIT_POLL: Duration = Duration::from_millis(50);

pub enum WrapEnd {
    ChildExited,
    StartFailed(String),
}

pub fn should_wrap_chat(is_chat_skin_on: bool, is_terminal: bool, colors: ColorMode) -> bool {
    is_chat_skin_on && is_terminal && colors == ColorMode::TrueColor
}

pub fn is_wrappable_program(program: &Path) -> bool {
    let extension = program
        .extension()
        .map(|extension| extension.to_ascii_lowercase());
    !matches!(
        extension
            .as_deref()
            .and_then(|extension| extension.to_str()),
        Some("cmd" | "bat")
    )
}

pub fn build_wrapped_command(
    claude: &Path,
    args: &[OsString],
    dir: &Path,
    has_hooks: bool,
) -> CommandBuilder {
    let mut command = CommandBuilder::new(claude);
    command.args(args);
    command.cwd(dir);
    if cfg!(unix) {
        command.env("PWD", dir);
    }
    if has_hooks {
        command.env("CLAUDE_CODE_DISABLE_TERMINAL_TITLE", "1");
    }
    if let Some(dir) = find_chosen_dir() {
        if let Some(plugins) = find_plugins_env(&dir) {
            command.env("CLAUDE_CODE_PLUGIN_CACHE_DIR", plugins);
        }
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    command.env("COLORTERM", "truecolor");
    command
}

pub fn build_emergency_restore() -> Vec<u8> {
    let modes = [9001, 1004, 2004, 1000, 1002, 1003, 1005, 1006, 1015];
    let mut out = String::new();
    for mode in modes {
        out.push_str(&format!("\x1b[?{mode}l"));
    }
    out.push_str("\x1b[<u\x1b[?1049l\x1b[0m\x1b[?25h\x1b]111\x1b\\");
    out.into_bytes()
}

pub fn write_emergency_restore() {
    write_to_console(&build_emergency_restore());
    let _ = disable_raw_mode();
    restore_saved_input_mode();
}

struct Spawned {
    child: Box<dyn Child + Send + Sync>,
    master: Box<dyn MasterPty + Send>,
    writer: SharedWriter,
    output: Receiver<Vec<u8>>,
}

fn read_until_closed(mut reader: Box<dyn Read + Send>, sender: mpsc::Sender<Vec<u8>>) {
    let mut buf = [0u8; 16384];
    loop {
        match reader.read(&mut buf) {
            Ok(count) if count > 0 => {
                let _ = sender.send(buf[..count].to_vec());
            }
            _ => return,
        }
    }
}

fn describe_error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn spawn_chat(command: CommandBuilder, cols: u16, rows: u16) -> Result<Spawned, String> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(describe_error)?;
    let child = pair.slave.spawn_command(command).map_err(describe_error)?;
    drop(pair.slave);
    let writer = pair.master.take_writer().map_err(describe_error)?;
    let reader = pair.master.try_clone_reader().map_err(describe_error)?;
    let (sender, output) = mpsc::channel();
    thread::spawn(move || read_until_closed(reader, sender));
    Ok(Spawned {
        child,
        master: pair.master,
        writer: Arc::new(Mutex::new(writer)),
        output,
    })
}

pub struct DroppingTerminal(pub File);

impl Write for DroppingTerminal {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _ = self.0.write_all(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Host {
    compositor: Compositor,
    master: Box<dyn MasterPty + Send>,
    writer: SharedWriter,
    output: Receiver<Vec<u8>>,
    out: BufWriter<DroppingTerminal>,
    size: (u16, u16),
    is_dirty: bool,
    last_frame: Option<Instant>,
}

pub fn is_batch_full(taken: usize, elapsed: Duration) -> bool {
    taken >= 256 * 1024 || elapsed >= Duration::from_millis(8)
}

fn is_frame_due(last_frame: Option<Instant>) -> bool {
    last_frame.is_none_or(|last| last.elapsed() >= FRAME_INTERVAL)
}

impl Host {
    fn answer_child(&self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::other("writer poisoned"))?;
        writer.write_all(bytes)?;
        writer.flush()
    }

    fn absorb(&mut self, bytes: &[u8]) -> io::Result<()> {
        let output = self.compositor.on_output(bytes);
        self.out.write_all(&output.to_terminal)?;
        let _ = self.answer_child(&output.to_child);
        self.is_dirty = true;
        Ok(())
    }

    fn pump(&mut self, wait: Duration) -> io::Result<()> {
        let first = match self.output.recv_timeout(wait) {
            Ok(bytes) => bytes,
            Err(RecvTimeoutError::Timeout) => return Ok(()),
            Err(RecvTimeoutError::Disconnected) => {
                thread::sleep(wait);
                return Ok(());
            }
        };
        let started = Instant::now();
        let mut taken = first.len();
        self.absorb(&first)?;
        while !is_batch_full(taken, started.elapsed()) {
            let Ok(bytes) = self.output.try_recv() else {
                break;
            };
            taken += bytes.len();
            self.absorb(&bytes)?;
        }
        self.out.flush()
    }

    fn render(&mut self) -> io::Result<()> {
        self.out.write_all(&self.compositor.render())?;
        self.out.flush()?;
        self.last_frame = Some(Instant::now());
        self.is_dirty = false;
        Ok(())
    }

    fn render_if_due(&mut self) -> io::Result<()> {
        if !self.is_dirty || !is_frame_due(self.last_frame) {
            return Ok(());
        }
        self.render()
    }

    fn follow_resize(&mut self) -> io::Result<()> {
        let Ok(current) = size() else {
            return Ok(());
        };
        if current == self.size {
            return Ok(());
        }
        let (cols, rows) = current;
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(io::Error::other)?;
        self.compositor.resize(cols, rows);
        self.size = current;
        self.is_dirty = true;
        self.color_edge()
    }

    fn color_edge(&mut self) -> io::Result<()> {
        self.out
            .write_all(self.compositor.build_edge_color().as_bytes())?;
        self.out.flush()
    }

    fn drain_after_exit(&mut self) -> io::Result<()> {
        let deadline = Instant::now() + Duration::from_millis(150);
        while Instant::now() < deadline {
            self.pump(PUMP_WAIT)?;
        }
        if self.is_dirty {
            return self.render();
        }
        Ok(())
    }

    fn run(&mut self, child: &mut (dyn Child + Send + Sync)) -> io::Result<()> {
        let mut resize_at = Instant::now() + RESIZE_POLL;
        let mut exit_check_at = Instant::now();
        let mut edge_at = Instant::now() + EDGE_REPEAT;
        loop {
            let wait = match self.is_dirty {
                true => PUMP_WAIT,
                false => EXIT_POLL,
            };
            self.pump(wait)?;
            self.render_if_due()?;
            if is_due(&mut resize_at, RESIZE_POLL) {
                self.follow_resize()?;
            }
            if is_due(&mut edge_at, EDGE_REPEAT) {
                self.color_edge()?;
            }
            if is_due(&mut exit_check_at, EXIT_POLL) && child.try_wait()?.is_some() {
                return self.drain_after_exit();
            }
        }
    }
}

pub fn run_wrapped_chat(command: CommandBuilder, look: ChatLook) -> WrapEnd {
    let (cols, rows) = match size() {
        Ok(current) => current,
        Err(error) => return WrapEnd::StartFailed(error.to_string()),
    };
    let terminal = match open_console_device() {
        Ok(device) => device,
        Err(error) => return WrapEnd::StartFailed(error.to_string()),
    };
    let mut spawned = match spawn_chat(command, cols, rows) {
        Ok(spawned) => spawned,
        Err(message) => return WrapEnd::StartFailed(message),
    };
    let raw_input = match enter_raw_input() {
        Ok(guard) => guard,
        Err(error) => {
            let _ = spawned.child.kill();
            let _ = spawned.child.wait();
            return WrapEnd::StartFailed(error.to_string());
        }
    };
    let forwarder = InputForwarder::start(spawned.writer.clone());
    let mut compositor = Compositor::new(look, cols, rows);
    let mut out = BufWriter::new(DroppingTerminal(terminal));
    let _ = out.write_all(&compositor.start());
    let _ = out.flush();
    let mut host = Host {
        compositor,
        master: spawned.master,
        writer: spawned.writer,
        output: spawned.output,
        out,
        size: (cols, rows),
        is_dirty: true,
        last_frame: None,
    };
    if host.run(spawned.child.as_mut()).is_err() {
        let _ = spawned.child.kill();
        let _ = spawned.child.wait();
    }
    forwarder.stop();
    let _ = host.out.write_all(&host.compositor.finish());
    drop(raw_input);
    let _ = host.out.flush();
    WrapEnd::ChildExited
}
