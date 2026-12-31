use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use portable_pty::CommandBuilder;

use super::bar::{BarTab, BarTarget, BarView};
use super::front::FrontEvent;
use super::panes::{has_room_for, place_panes};
use super::report::{describe_state, needs_answer, rank_urgency};
use super::sessions::{SessionLookup, list_all_sessions};
use super::split::find_shown;
use super::tab::{ChatStart, ChatTab, TabKind, WakeUp};
use crate::chats::Chat;
use crate::features::account_switch::AccountSwitch;
use crate::features::chat_wrap::look::{ChatLook, build_chat_look};
use crate::features::companion::{find_mood, pick_face};
use crate::features::picker::Outcome;
use crate::features::popups::{Popup, Popups};
use crate::features::tab_status::hook::TabState;
use crate::organize::SavedChat;
use crate::skin::{Colors, Companion, Skin, TabMarks};
use crate::term::Painter;
use crate::ui::Rect;

pub struct TabHost {
    pub tabs: Vec<ChatTab>,
    pub selected: Option<u64>,
    pub merged: Vec<u64>,
    pub look: ChatLook,
    pub colors: Colors,
    pub marks: TabMarks,
    pub painter: Painter,
    pub launcher_dir: PathBuf,
    pub has_window_titles: bool,
    pub has_alerts: bool,
    pub is_after_starter: bool,
    pub is_on: bool,
    pub companion: Option<Companion>,
    pub started: Instant,
    pub notice: Option<String>,
    pub popups: Popups,
    pub account_switch: AccountSwitch,
    pub is_leaving_chats: bool,
    pub next_start: Option<Outcome>,
    pub next_popup: Option<Popup>,
    pub set_name: String,
    pub home_zones: Vec<(Range<usize>, BarTarget)>,
    pub lookup: SessionLookup,
    pub saved: Vec<SavedChat>,
    pub(super) events: Receiver<FrontEvent>,
    pub(super) sender: Sender<FrontEvent>,
    pub(super) is_output_pending: Arc<AtomicBool>,
    next_id: u64,
}

pub fn read_terminal_size() -> (u16, u16) {
    crossterm::terminal::size().unwrap_or((120, 30))
}

pub fn find_chat_area((cols, rows): (u16, u16)) -> Rect {
    Rect {
        x: 0,
        y: 1,
        w: usize::from(cols),
        h: usize::from(rows).saturating_sub(1),
    }
}

impl TabHost {
    pub fn new(launcher_dir: &Path, skin: &Skin, painter: Painter) -> TabHost {
        let (sender, events) = mpsc::channel();
        TabHost {
            tabs: Vec::new(),
            selected: None,
            merged: Vec::new(),
            look: build_chat_look(skin),
            colors: skin.colors.clone(),
            marks: skin.tab.clone(),
            painter: painter.with_glyphs(&skin.glyphs),
            launcher_dir: launcher_dir.to_path_buf(),
            has_window_titles: true,
            has_alerts: true,
            is_after_starter: false,
            is_on: false,
            companion: None,
            started: Instant::now(),
            notice: None,
            popups: Popups::default(),
            account_switch: AccountSwitch::new(launcher_dir),
            is_leaving_chats: false,
            next_start: None,
            next_popup: None,
            set_name: String::new(),
            home_zones: Vec::new(),
            lookup: SessionLookup::default(),
            saved: Vec::new(),
            events,
            sender,
            is_output_pending: Arc::new(AtomicBool::new(false)),
            next_id: 1,
        }
    }

    pub fn show_skin(&mut self, skin: &Skin, painter: Painter) {
        self.look = build_chat_look(skin);
        self.colors = skin.colors.clone();
        self.marks = skin.tab.clone();
        self.painter = painter.with_glyphs(&skin.glyphs);
        for tab in &self.tabs {
            tab.show_look(&self.look);
        }
    }

    pub fn open(&mut self, start: ChatStart, command: CommandBuilder) -> Result<u64, String> {
        let area = find_chat_area(read_terminal_size());
        let id = self.next_id;
        let wake_up = WakeUp {
            events: self.sender.clone(),
            is_pending: self.is_output_pending.clone(),
        };
        let size = (area.w as u16, area.h as u16);
        let mut tab = ChatTab::open(id, start, command, size, &self.look, wake_up)?;
        tab.claude_dir = self.find_account_dir().to_path_buf();
        self.next_id += 1;
        self.tabs.push(tab);
        self.select(id);
        Ok(id)
    }

    pub fn find(&self, id: u64) -> Option<&ChatTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut ChatTab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn select(&mut self, id: u64) {
        if self.find(id).is_some() {
            self.selected = Some(id);
        }
    }

    pub fn find_neighbor(&self, step: isize) -> Option<u64> {
        let order = self.list_bar_order().concat();
        let current = order.iter().position(|id| Some(*id) == self.selected)? as isize;
        let next = (current + step).rem_euclid(order.len() as isize) as usize;
        order.get(next).copied()
    }

    pub fn find_most_urgent(&self, is_home: bool) -> Option<u64> {
        let rank = |tab: &ChatTab| {
            let live = tab.live();
            rank_urgency(&live.state, live.is_seen)
        };
        let is_selected = |tab: &ChatTab| Some(tab.id) == self.selected;
        let after_selected = self
            .tabs
            .iter()
            .position(is_selected)
            .map_or(0, |at| at + 1);
        let (before, after) = self.tabs.split_at(after_selected);
        after
            .iter()
            .chain(before)
            .rev()
            .filter(|tab| is_home || !is_selected(tab))
            .map(|tab| (rank(tab), tab.id))
            .filter(|(urgency, _)| matches!(urgency, 1 | 3))
            .max_by_key(|(urgency, _)| *urgency)
            .map(|(_, id)| id)
    }

    pub fn list_panes(&self) -> Vec<(u64, Rect)> {
        let area = find_chat_area(read_terminal_size());
        let shown = Some(find_shown(&self.merged, self.selected))
            .filter(|shown| has_room_for(shown.len(), area))
            .unwrap_or_else(|| self.selected.into_iter().collect());
        let places = place_panes(shown.len(), area);
        shown.into_iter().zip(places).collect()
    }

    pub fn fit_tabs(&mut self) {
        let area = find_chat_area(read_terminal_size());
        let panes = self.list_panes();
        for tab in &mut self.tabs {
            let pane = panes
                .iter()
                .find(|(id, _)| *id == tab.id)
                .map_or(area, |(_, pane)| *pane);
            tab.resize((pane.w as u16, pane.h as u16));
        }
    }

    pub fn remove(&mut self, id: u64) {
        let index = self.tabs.iter().position(|tab| tab.id == id);
        self.tabs.retain(|tab| tab.id != id);
        let partner = self.leave_split(id);
        if self.selected != Some(id) {
            return;
        }
        let neighbor = index.and_then(|index| self.tabs.get(index).or(self.tabs.last()));
        self.selected = partner.or(neighbor.map(|tab| tab.id));
    }

    pub fn note_exits(&mut self) -> Vec<u64> {
        let ended: Vec<u64> = self
            .tabs
            .iter_mut()
            .filter_map(|tab| tab.note_exit().then_some(tab.id))
            .collect();
        ended
            .into_iter()
            .filter(|id| {
                self.find(*id)
                    .and_then(|tab| tab.exit.as_ref())
                    .is_some_and(|exit| !exit.should_keep_screen())
            })
            .collect()
    }

    pub fn find_tab_of(&self, chat: &Chat) -> Option<u64> {
        self.tabs
            .iter()
            .filter(|tab| tab.exit.is_none())
            .find(|tab| {
                let open_id = tab.start.chat_id.as_ref();
                open_id == Some(&chat.id)
                    || open_id.is_some_and(|id| chat.previous_ids.contains(id))
            })
            .map(|tab| tab.id)
    }

    pub fn refresh_sessions(&mut self) {
        let needs_list = self.tabs.iter().any(|tab| {
            tab.exit.is_none()
                && (tab.start.chat_id.is_none() || tab.start.kind == TabKind::Attached)
        });
        if needs_list {
            self.lookup.refresh(self.list_account_dirs());
        }
    }

    pub fn follow_sessions(&mut self) {
        if self.lookup.take_news() {
            self.learn_from_sessions();
        }
    }

    pub(super) fn learn_from_sessions_now(&mut self) {
        let sessions = list_all_sessions(&self.list_account_dirs());
        self.lookup.remember(sessions);
        self.learn_from_sessions();
    }

    pub(super) fn has_unnamed_chat(&self) -> bool {
        self.tabs
            .iter()
            .any(|tab| tab.exit.is_none() && tab.start.chat_id.is_none())
    }

    fn learn_from_sessions(&mut self) {
        for tab in &mut self.tabs {
            let found = match tab.start.kind {
                TabKind::Own => tab
                    .find_process_id()
                    .and_then(|pid| self.lookup.find_by_process(pid)),
                TabKind::Attached => self
                    .lookup
                    .find_background(&tab.start.chat_id.iter().collect::<Vec<_>>()),
            };
            let Some(session) = found else {
                continue;
            };
            if tab.start.kind == TabKind::Attached {
                tab.live().enter_state(session.read_state());
            }
            tab.start.chat_id = Some(session.session_id);
        }
    }

    pub fn look_up_sessions(&self) {
        if self.is_on || self.was_ever_on() {
            self.lookup.refresh(self.list_account_dirs());
        }
    }

    pub fn list_live_notes(&self) -> BTreeMap<String, String> {
        let mut notes: BTreeMap<String, String> = self
            .lookup
            .list_background_chats()
            .into_iter()
            .map(|id| (id, "in the background".to_string()))
            .collect();
        for tab in self.tabs.iter().filter(|tab| tab.exit.is_none()) {
            let Some(chat_id) = &tab.start.chat_id else {
                continue;
            };
            let note = describe_state(&tab.live().state);
            notes.insert(chat_id.clone(), note.to_string());
        }
        notes
    }

    pub fn find_waiting_name(&self) -> Option<String> {
        self.tabs
            .iter()
            .find(|tab| tab.exit.is_none() && needs_answer(&tab.live().state))
            .map(|tab| tab.find_name())
    }

    pub fn count_open(&self) -> usize {
        self.tabs.iter().filter(|tab| tab.exit.is_none()).count()
    }

    pub fn count_working(&self) -> usize {
        self.tabs
            .iter()
            .filter(|tab| tab.exit.is_none() && tab.live().state == TabState::Working)
            .count()
    }

    pub fn build_companion_face(&self, is_away: bool) -> String {
        let Some(companion) = &self.companion else {
            return String::new();
        };
        let mood = find_mood(self, is_away);
        pick_face(companion, mood, self.started.elapsed().as_millis()).to_string()
    }

    fn build_bar_tab(&self, id: u64) -> Option<BarTab> {
        let index = self.tabs.iter().position(|tab| tab.id == id)?;
        let tab = &self.tabs[index];
        let name = tab.find_name().replace(['\u{fe0f}', '\u{200d}'], "");
        let live = tab.live();
        Some(BarTab {
            id,
            number: index + 1,
            name,
            state: live.state.clone(),
            is_seen: live.is_seen,
            has_ended: tab.exit.is_some(),
        })
    }

    pub fn view_bar(&self, is_home: bool, face: &str, keys: &str) -> BarView {
        let tabs = self
            .list_bar_order()
            .iter()
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.build_bar_tab(*id))
                    .collect()
            })
            .collect();
        let selected = match (is_home, self.selected) {
            (false, Some(id)) => BarTarget::Tab(id),
            _ => BarTarget::Home,
        };
        BarView {
            tabs,
            selected,
            face: face.to_string(),
            keys: keys.to_string(),
        }
    }
}
