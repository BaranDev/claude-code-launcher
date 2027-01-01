use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::ops::Range;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::bar::{BarTarget, find_bar_target, paint_bar, pick_split_color};
use super::host::{TabHost, read_terminal_size};
use super::keys::{KeyFilter, MouseReport, Piece, TabCommand};
use super::panes::{build_empty_frame, copy_frame, cut_backdrop, draw_rules};
use super::tab::TabKind;
use crate::color::{Rgb, average_edges};
use crate::features::chat_wrap::look::{EDGE_REPEAT, build_backdrop, build_edge_sequence, is_due};
use crate::features::chat_wrap::modes::MirroredModes;
use crate::features::chat_wrap::raw_input::{InputForwarder, enter_raw_input};
use crate::features::chat_wrap::render::{Frame, paint_frame, write_frame_diff};
use crate::features::chat_wrap::screen::ChatScreen;
use crate::features::chat_wrap::session::DroppingTerminal;
use crate::features::popups::ClickedCard;
use crate::profiles::find_next_account;
use crate::term::session::open_console_device;

pub const NEXT_ACCOUNT_KEY: &str = "c switch account";
pub const SINGLE_KEYS: &str =
    "h home   1-9 chat   l list   n waiting   s split   a save   x close   q quit";
pub const SPLIT_KEYS: &str =
    "h home   1-9 chat   n waiting   s split   o other side   a save   x close   q quit";

pub enum FrontEvent {
    Input(Vec<u8>),
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontEnd {
    Home,
    AskList,
    AskClose(u64),
    AskSave,
    AskQuit,
}

struct ChannelWriter(Sender<FrontEvent>);

impl Write for ChannelWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .send(FrontEvent::Input(bytes.to_vec()))
            .map_err(io::Error::other)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Front<'a> {
    host: &'a mut TabHost,
    out: BufWriter<DroppingTerminal>,
    filter: KeyFilter,
    modes: MirroredModes,
    size: (u16, u16),
    backdrop: Vec<Rgb>,
    previous: Option<Frame>,
    zones: Vec<(Range<usize>, BarTarget)>,
    window_signals: String,
    face: String,
    is_dirty: bool,
    last_frame: Option<Instant>,
}

pub fn run_front(host: &mut TabHost) -> io::Result<FrontEnd> {
    while host.events.try_recv().is_ok() {}
    host.is_output_pending.store(false, Ordering::SeqCst);
    host.popups.keep_only_chats();
    if let Some(popup) = host.next_popup.take() {
        host.popups.show(popup);
    }
    let terminal = open_console_device()?;
    let raw_input = enter_raw_input()?;
    let input = Box::new(ChannelWriter(host.sender.clone()));
    let forwarder = InputForwarder::start(Arc::new(Mutex::new(input)));
    let mut front = Front::new(host, terminal);
    let end = front.run();
    forwarder.stop();
    front.leave();
    drop(raw_input);
    end
}

fn needs_close_question(host: &TabHost, id: u64) -> bool {
    host.find(id).is_some_and(|tab| {
        tab.exit.is_none() && (tab.start.kind == TabKind::Attached || !tab.live().is_at_rest())
    })
}

impl<'a> Front<'a> {
    fn new(host: &'a mut TabHost, terminal: File) -> Front<'a> {
        let size = read_terminal_size();
        let backdrop = build_backdrop(&host.look, size.0, size.1);
        host.fit_tabs();
        Front {
            host,
            out: BufWriter::new(DroppingTerminal(terminal)),
            filter: KeyFilter::default(),
            modes: MirroredModes::default(),
            size,
            backdrop,
            previous: None,
            zones: Vec::new(),
            window_signals: String::new(),
            face: String::new(),
            is_dirty: true,
            last_frame: None,
        }
    }

    fn run(&mut self) -> io::Result<FrontEnd> {
        self.out.write_all(b"\x1b[?1049h\x1b[2J")?;
        self.color_edge()?;
        let mut check_at = Instant::now();
        let mut edge_at = Instant::now() + EDGE_REPEAT;
        loop {
            let step = self.host.popups.find_wait(Duration::from_millis(50));
            let wait = match self.is_dirty {
                true => Duration::from_millis(8),
                false => step,
            };
            let received = self.host.events.recv_timeout(wait).ok();
            let mut pieces = match received {
                Some(FrontEvent::Input(bytes)) => self.filter.feed(&bytes),
                Some(FrontEvent::Output) => self.note_output(),
                None => Vec::new(),
            };
            pieces.extend(self.filter.release_stale());
            for piece in pieces {
                if let Some(end) = self.take_piece(piece) {
                    return Ok(end);
                }
            }
            if is_due(&mut check_at, step) && self.check_tabs()? {
                return Ok(FrontEnd::Home);
            }
            if is_due(&mut edge_at, EDGE_REPEAT) {
                self.color_edge()?;
                self.host.refresh_sessions();
            }
            self.render_if_due()?;
        }
    }

    fn note_output(&mut self) -> Vec<Piece> {
        self.host.is_output_pending.store(false, Ordering::SeqCst);
        self.is_dirty = true;
        Vec::new()
    }

    fn take_piece(&mut self, piece: Piece) -> Option<FrontEnd> {
        match piece {
            Piece::Pass(bytes) => self.send_to_chat(&bytes),
            Piece::Mouse(report) => self.take_mouse(report),
            Piece::Command(command) => self.run_command(command),
        }
    }

    fn send_to_chat(&mut self, bytes: &[u8]) -> Option<FrontEnd> {
        let id = self.host.selected?;
        let tab = self.host.find(id)?;
        if tab.exit.is_none() {
            tab.send(bytes);
            return None;
        }
        let is_focus_report = bytes == b"\x1b[I" || bytes == b"\x1b[O";
        if is_focus_report {
            return None;
        }
        self.host.remove(id);
        Some(FrontEnd::Home)
    }

    fn take_mouse(&mut self, report: MouseReport) -> Option<FrontEnd> {
        let (col, row) = (
            usize::from(report.col.max(1)) - 1,
            usize::from(report.row.max(1)) - 1,
        );
        let is_click = report.is_press && report.button == 0;
        let target = find_bar_target(&self.zones, col).filter(|_| row == 0);
        if is_click && !matches!(target, Some(BarTarget::Key(_))) {
            self.is_dirty |= self.filter.forget_starter();
        }
        if is_click && let Some(card) = self.host.popups.take_click(col, row) {
            return match card {
                ClickedCard::Message(popup) => self.show_tab(popup.tab),
                ClickedCard::Pinned => self.answer_switch(),
            };
        }
        if row == 0 {
            return self.show_target(target.filter(|_| is_click)?);
        }
        let (id, pane) = self
            .host
            .list_panes()
            .into_iter()
            .find(|(_, pane)| pane.contains(col, row))?;
        if is_click && self.host.selected != Some(id) {
            self.host.select(id);
            self.is_dirty = true;
        }
        let tab = self.host.find(id)?;
        let wants_mouse = !tab.live().modes().mouse_modes.is_empty();
        if !wants_mouse || tab.exit.is_some() {
            return None;
        }
        let moved = MouseReport {
            col: (col - pane.x + 1) as u16,
            row: (row - pane.y + 1) as u16,
            ..report
        };
        tab.send(&moved.encode());
        None
    }

    fn show_target(&mut self, target: BarTarget) -> Option<FrontEnd> {
        match target {
            BarTarget::Home => Some(FrontEnd::Home),
            BarTarget::Tab(id) => self.show_tab(Some(id)),
            BarTarget::Hidden => Some(FrontEnd::AskList),
            BarTarget::Key(letter) => {
                let bytes = match letter {
                    'F' => "\x1bOQ".to_string(),
                    letter => letter.to_string(),
                };
                let pieces = self.filter.feed(bytes.as_bytes());
                self.is_dirty = true;
                pieces.into_iter().find_map(|piece| self.take_piece(piece))
            }
        }
    }

    fn show_tab(&mut self, id: Option<u64>) -> Option<FrontEnd> {
        self.host.select(id?);
        self.host.fit_tabs();
        self.is_dirty = true;
        None
    }

    fn run_command(&mut self, command: TabCommand) -> Option<FrontEnd> {
        self.is_dirty = true;
        match command {
            TabCommand::ShowHome => Some(FrontEnd::Home),
            TabCommand::ShowList => Some(FrontEnd::AskList),
            TabCommand::Quit => Some(FrontEnd::AskQuit),
            TabCommand::SaveTabs => Some(FrontEnd::AskSave),
            TabCommand::Close => self.close_selected(),
            TabCommand::Show(index) => self.show_tab(self.host.tabs.get(index).map(|tab| tab.id)),
            TabCommand::ShowPrevious => self.show_tab(self.host.find_neighbor(-1)),
            TabCommand::ShowNext => self.show_tab(self.host.find_neighbor(1)),
            TabCommand::ShowNextWaiting => self.show_tab(self.host.find_most_urgent(false)),
            TabCommand::ToggleSplit => {
                self.host.toggle_split();
                self.host.fit_tabs();
                None
            }
            TabCommand::FocusNextPane => {
                self.host.focus_next_pane();
                None
            }
            TabCommand::AnswerSwitch => self.answer_switch(),
            TabCommand::SendStarterKey => self.send_to_chat(b"\x1bOQ"),
            TabCommand::WaitForKey | TabCommand::Cancel => None,
        }
    }

    fn answer_switch(&mut self) -> Option<FrontEnd> {
        self.host.account_switch.press();
        None
    }

    fn close_selected(&mut self) -> Option<FrontEnd> {
        let id = self.host.selected?;
        if needs_close_question(self.host, id) {
            return Some(FrontEnd::AskClose(id));
        }
        self.host.remove(id);
        Some(FrontEnd::Home)
    }

    fn check_tabs(&mut self) -> io::Result<bool> {
        self.follow_resize()?;
        self.host.follow_sessions();
        let selected = self.host.selected;
        let ended = self.host.note_exits();
        let is_selected_gone = ended.iter().any(|id| Some(*id) == selected);
        let face = self.host.build_companion_face(false);
        self.is_dirty |= !ended.is_empty() || face != self.face;
        self.face = face;
        for id in ended {
            self.host.remove(id);
        }
        self.host.fit_tabs();
        self.host.follow_account_switch();
        if self.last_frame.is_some() && self.host.bring_stopped_chat() {
            self.host.fit_tabs();
            self.is_dirty = true;
        }
        self.pass_signals()?;
        let must_leave = is_selected_gone || self.host.account_switch.has_answer();
        Ok(must_leave || self.host.tabs.is_empty())
    }

    fn pass_signals(&mut self) -> io::Result<()> {
        let visible: Vec<u64> = self.host.list_panes().iter().map(|(id, _)| *id).collect();
        let alerts = self.host.take_alerts(&visible);
        self.out.write_all(&alerts)?;
        self.is_dirty |= !alerts.is_empty() || self.host.update_popups(self.size);
        for tab in &self.host.tabs {
            let mut live = tab.live();
            let signals = std::mem::take(&mut live.signals);
            let clipboard = std::mem::take(&mut live.clipboard);
            drop(live);
            self.out.write_all(&signals)?;
            if visible.contains(&tab.id) {
                self.out.write_all(&clipboard)?;
            }
        }
        let window_signals = self.host.build_window_signals(false);
        if window_signals != self.window_signals {
            self.out.write_all(window_signals.as_bytes())?;
            self.window_signals = window_signals;
        }
        self.out.flush()
    }

    fn follow_resize(&mut self) -> io::Result<()> {
        let size = read_terminal_size();
        if size == self.size {
            return Ok(());
        }
        self.size = size;
        self.backdrop = build_backdrop(&self.host.look, size.0, size.1);
        self.previous = None;
        self.is_dirty = true;
        self.out.write_all(b"\x1b[0m\x1b[2J")?;
        self.color_edge()
    }

    fn color_edge(&mut self) -> io::Result<()> {
        let edge = average_edges(&self.backdrop, usize::from(self.size.0));
        self.out.write_all(build_edge_sequence(edge).as_bytes())?;
        self.out.flush()
    }

    fn render_if_due(&mut self) -> io::Result<()> {
        let is_early = self
            .last_frame
            .is_some_and(|last| last.elapsed() < Duration::from_millis(16));
        if !self.is_dirty || is_early {
            return Ok(());
        }
        self.render()
    }

    fn paint_bar_row(&mut self) -> Frame {
        let cols = self.size.0;
        let is_split = self.host.list_panes().len() > 1;
        let keys = match (self.filter.is_after_starter(), is_split) {
            (false, _) => "F2 menu",
            (true, false) => SINGLE_KEYS,
            (true, true) => SPLIT_KEYS,
        };
        let has_other_account =
            self.filter.is_after_starter() && find_next_account(&self.host.launcher_dir).is_some();
        let hint = match has_other_account {
            true => format!("{keys}   {NEXT_ACCOUNT_KEY}"),
            false => keys.to_string(),
        };
        let view = self.host.view_bar(false, &self.face, &hint);
        let painter = &self.host.painter;
        let bar = paint_bar(&view, usize::from(cols), &self.host.colors, painter);
        self.zones = bar.zones;
        let mut strip = ChatScreen::new(cols, 1);
        strip.feed(b"\x1b[?7l");
        strip.feed(bar.text.as_bytes());
        let backdrop = self
            .backdrop
            .get(..usize::from(cols))
            .unwrap_or(&self.backdrop);
        paint_frame(&strip, &self.host.look, backdrop)
    }

    fn render(&mut self) -> io::Result<()> {
        let (cols, rows) = self.size;
        let bar = self.paint_bar_row();
        let rule = pick_split_color(&self.host.colors);
        let mut frame = build_empty_frame(cols, rows, &self.backdrop, rule);
        copy_frame(&mut frame, bar, 0, 0);
        let panes = self.host.list_panes();
        let mut cursor = None;
        for (id, pane) in &panes {
            let Some(tab) = self.host.find(*id) else {
                continue;
            };
            let backdrop = cut_backdrop(&self.backdrop, usize::from(cols), *pane);
            let live = tab.live();
            let has_right_size = live.screen.size() == (pane.w as u16, pane.h as u16);
            if !has_right_size {
                continue;
            }
            let painted = paint_frame(&live.screen, &self.host.look, &backdrop);
            copy_frame(&mut frame, painted, pane.x, pane.y);
            if self.host.selected == Some(*id) && live.screen.is_cursor_visible() {
                let (col, row) = live.screen.cursor();
                cursor = Some((col + pane.x as u16, row + pane.y as u16));
            }
        }
        if panes.len() > 1 {
            let areas: Vec<_> = panes.iter().map(|(_, pane)| *pane).collect();
            draw_rules(&mut frame, &areas, self.host.painter.is_unicode());
        }
        self.draw_popups(&mut frame);
        self.sync_modes()?;
        let bytes = write_frame_diff(self.previous.as_ref(), &frame, cursor);
        self.out.write_all(&bytes)?;
        self.out.flush()?;
        self.previous = Some(frame);
        self.last_frame = Some(Instant::now());
        self.is_dirty = false;
        Ok(())
    }

    fn draw_popups(&self, frame: &mut Frame) {
        for card in self.host.popups.cards() {
            let mut screen = ChatScreen::new(card.place.w.max(1) as u16, card.rows.len() as u16);
            screen.feed(b"\x1b[?7l");
            for (index, row) in card.rows.iter().enumerate() {
                screen.feed(format!("\x1b[{};1H{row}", index + 1).as_bytes());
            }
            let painted = paint_frame(&screen, &self.host.look, &[]);
            copy_frame(frame, painted, card.place.x, card.place.y);
        }
    }

    fn sync_modes(&mut self) -> io::Result<()> {
        let selected = self.host.selected.and_then(|id| self.host.find(id));
        let wanted = selected
            .filter(|tab| tab.exit.is_none())
            .map(|tab| tab.live().modes().clone())
            .unwrap_or_default();
        let mut out = Vec::new();
        self.modes.sync(&wanted, true, &mut out);
        self.out.write_all(&out)
    }

    fn leave(&mut self) {
        let mut out = Vec::new();
        self.modes.turn_off(&mut out);
        out.extend_from_slice(b"\x1b[0m\x1b[?1049l");
        let _ = self.out.write_all(&out);
        let _ = self.out.flush();
    }
}
