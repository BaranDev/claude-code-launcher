use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::front::FrontEvent;
use super::report::parse_tab_report;
use crate::features::chat_wrap::look::ChatLook;
use crate::features::chat_wrap::screen::ChatScreen;
use crate::features::chat_wrap::sniff::{InputModes, OutputSniffer};
use crate::features::tab_status::hook::TabState;

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct LiveChat {
    pub screen: ChatScreen,
    pub state: TabState,
    pub is_seen: bool,
    pub signals: Vec<u8>,
    pub clipboard: Vec<u8>,
    pub notices: Vec<TabState>,
    pub has_messages: bool,
    pub has_report: bool,
    reported_name: Option<String>,
    sniffer: OutputSniffer,
}

impl LiveChat {
    pub fn new(cols: u16, rows: u16, look: &ChatLook) -> LiveChat {
        let mut screen = ChatScreen::new(cols, rows);
        screen.set_query_colors(look.foreground, look.base, look.palette);
        LiveChat {
            screen,
            state: TabState::Quiet,
            is_seen: true,
            signals: Vec::new(),
            clipboard: Vec::new(),
            notices: Vec::new(),
            has_messages: false,
            has_report: false,
            reported_name: None,
            sniffer: OutputSniffer::new(),
        }
    }

    pub fn modes(&self) -> &InputModes {
        self.sniffer.modes()
    }

    pub fn absorb(&mut self, bytes: &[u8]) -> Vec<u8> {
        for sequence in self.sniffer.scan(bytes) {
            self.sort_signal(sequence);
        }
        self.screen.feed(bytes);
        let _ = self.screen.take_scrolled_out();
        self.screen.take_replies()
    }

    pub fn is_at_rest(&self) -> bool {
        self.has_report && matches!(self.state, TabState::Quiet | TabState::YourTurn)
    }

    fn sort_signal(&mut self, sequence: Vec<u8>) {
        if let Some((state, name)) = parse_tab_report(&sequence) {
            self.enter_state(state);
            self.has_report = true;
            self.reported_name = Some(name).filter(|name| !name.is_empty());
            return;
        }
        if sequence.starts_with(b"\x1b]52;") {
            self.clipboard = sequence;
            return;
        }
        let is_notification =
            sequence.starts_with(b"\x1b]9;") && !sequence.starts_with(b"\x1b]9;4");
        if sequence == [0x07] || is_notification {
            self.signals.extend(sequence);
            self.signals.truncate(4096);
        }
    }

    pub fn enter_state(&mut self, state: TabState) {
        if self.state == state {
            return;
        }
        self.is_seen = false;
        self.has_messages |= state == TabState::Working;
        self.notices.push(state.clone());
        self.state = state;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Own,
    Attached,
}

#[derive(Clone, Debug)]
pub struct ChatStart {
    pub title: String,
    pub chat_id: Option<String>,
    pub folder: String,
    pub is_resumed: bool,
    pub kind: TabKind,
    pub background_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabExit {
    pub code: u32,
    pub ran_for: Duration,
}

impl TabExit {
    pub fn should_keep_screen(&self) -> bool {
        self.code != 0 || self.ran_for < Duration::from_secs(5)
    }
}

pub struct ChatTab {
    pub id: u64,
    pub start: ChatStart,
    pub exit: Option<TabExit>,
    pub claude_dir: PathBuf,
    pub has_hit_limit: bool,
    live: Arc<Mutex<LiveChat>>,
    child: Box<dyn Child + Send + Sync>,
    master: Box<dyn MasterPty + Send>,
    writer: SharedWriter,
    started: Instant,
    size: (u16, u16),
}

#[derive(Clone)]
pub struct WakeUp {
    pub events: Sender<FrontEvent>,
    pub is_pending: Arc<AtomicBool>,
}

impl WakeUp {
    fn notify(&self) {
        if !self.is_pending.swap(true, Ordering::SeqCst) {
            let _ = self.events.send(FrontEvent::Output);
        }
    }
}

fn lock_live(live: &Mutex<LiveChat>) -> MutexGuard<'_, LiveChat> {
    live.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write_to_chat(writer: &SharedWriter, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let mut writer = writer
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ = writer.write_all(bytes);
    let _ = writer.flush();
}

fn read_chat_output(
    mut reader: Box<dyn Read + Send>,
    live: Arc<Mutex<LiveChat>>,
    writer: SharedWriter,
    wake_up: WakeUp,
) {
    let mut buffer = [0u8; 16384];
    while let Ok(count) = reader.read(&mut buffer) {
        if count == 0 {
            break;
        }
        let replies = lock_live(&live).absorb(&buffer[..count]);
        write_to_chat(&writer, &replies);
        wake_up.notify();
    }
    wake_up.notify();
}

fn build_pty_size((cols, rows): (u16, u16)) -> PtySize {
    PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

impl ChatTab {
    pub fn open(
        id: u64,
        start: ChatStart,
        command: CommandBuilder,
        size: (u16, u16),
        look: &ChatLook,
        wake_up: WakeUp,
    ) -> Result<ChatTab, String> {
        let pair = native_pty_system()
            .openpty(build_pty_size(size))
            .map_err(|error| error.to_string())?;
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| error.to_string())?;
        drop(pair.slave);
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| error.to_string())?;
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| error.to_string())?;
        let writer: SharedWriter = Arc::new(Mutex::new(writer));
        let live = Arc::new(Mutex::new(LiveChat::new(size.0, size.1, look)));
        let (reading, answering) = (live.clone(), writer.clone());
        thread::spawn(move || read_chat_output(reader, reading, answering, wake_up));
        Ok(ChatTab {
            id,
            start,
            exit: None,
            claude_dir: PathBuf::new(),
            has_hit_limit: false,
            live,
            child,
            master: pair.master,
            writer,
            started: Instant::now(),
            size,
        })
    }

    pub fn live(&self) -> MutexGuard<'_, LiveChat> {
        lock_live(&self.live)
    }

    pub fn send(&self, bytes: &[u8]) {
        write_to_chat(&self.writer, bytes);
    }

    pub fn find_process_id(&self) -> Option<u32> {
        self.child.process_id()
    }

    pub fn resize(&mut self, size: (u16, u16)) {
        if self.size == size {
            return;
        }
        self.size = size;
        let _ = self.master.resize(build_pty_size(size));
        self.live().screen.resize(size.0, size.1);
    }

    pub fn show_look(&self, look: &ChatLook) {
        self.live()
            .screen
            .set_query_colors(look.foreground, look.base, look.palette);
    }

    pub fn note_exit(&mut self) -> bool {
        if self.exit.is_some() {
            return false;
        }
        let Ok(Some(status)) = self.child.try_wait() else {
            return false;
        };
        self.exit = Some(TabExit {
            code: status.exit_code(),
            ran_for: self.started.elapsed(),
        });
        true
    }

    pub fn has_nothing_to_keep(&self) -> bool {
        let live = self.live();
        !self.start.is_resumed && live.has_report && !live.has_messages
    }

    pub fn stop(&mut self) {
        if self.exit.is_none() {
            let _ = self.child.kill();
        }
    }

    pub fn find_name(&self) -> String {
        let live = self.live();
        match &live.reported_name {
            Some(name) => name.clone(),
            None => self.start.title.clone(),
        }
    }

    pub fn read_screen_text(&self) -> Vec<String> {
        let live = self.live();
        let (cols, rows) = live.screen.size();
        (0..rows)
            .map(|row| {
                let mut line = String::new();
                for col in 0..cols {
                    live.screen.cell(col, row).text.push_onto(&mut line);
                }
                line.trim_end().to_string()
            })
            .collect()
    }
}

impl Drop for ChatTab {
    fn drop(&mut self) {
        self.stop();
    }
}
