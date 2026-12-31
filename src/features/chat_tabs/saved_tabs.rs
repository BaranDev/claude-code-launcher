use std::path::Path;

use super::close_box::show_progress;
use super::host::TabHost;
use super::open::{is_same_folder, list_chat_ids};
use super::tab::{ChatTab, TabKind};
use crate::chats::{Chat, has_empty_transcript};
use crate::features::picker::Outcome;
use crate::features::popups::{Popup, PopupKind};
use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::features::tools::text_input::ask_text;
use crate::log::log_event;
use crate::organize::{SavedChat, TabSet, TabSets};
use crate::term::session::Session;
use crate::text::has_tab_or_line_break;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SkipReason {
    Gone,
    OtherWindow,
    NoFolder,
    NotStarted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Skipped {
    pub name: String,
    pub reason: SkipReason,
}

pub fn describe_chat_count(count: usize) -> String {
    match count {
        1 => "1 chat".to_string(),
        count => format!("{count} chats"),
    }
}

pub fn find_saved_chat<'c>(chats: &'c [Chat], saved: &SavedChat) -> Option<&'c Chat> {
    let id = saved.chat_id.as_ref()?;
    let same = chats.iter().find(|chat| &chat.id == id);
    same.or_else(|| chats.iter().find(|chat| list_chat_ids(chat).contains(&id)))
}

fn describe_reason(names: &[&str], reason: SkipReason) -> Option<String> {
    let (who, is_one) = match names {
        [] => return None,
        [name] => (name.to_string(), true),
        names => (format!("{} chats", names.len()), false),
    };
    let words = match (reason, is_one) {
        (SkipReason::Gone, true) => "is no longer here",
        (SkipReason::Gone, false) => "are no longer here",
        (SkipReason::OtherWindow, true) => "is open in another window",
        (SkipReason::OtherWindow, false) => "are open in another window",
        (SkipReason::NoFolder, true) => "has no folder anymore",
        (SkipReason::NoFolder, false) => "have no folder anymore",
        (SkipReason::NotStarted, _) => "did not start",
    };
    Some(format!("{who} {words}."))
}

pub(super) fn describe_skipped(skipped: &[Skipped]) -> Option<Popup> {
    let lines: Vec<String> = [
        SkipReason::OtherWindow,
        SkipReason::Gone,
        SkipReason::NoFolder,
        SkipReason::NotStarted,
    ]
    .into_iter()
    .filter_map(|reason| {
        let same = skipped.iter().filter(|one| one.reason == reason);
        let names: Vec<&str> = same.map(|one| one.name.as_str()).collect();
        describe_reason(&names, reason)
    })
    .collect();
    (!lines.is_empty()).then(|| Popup {
        title: format!("{} did not open", describe_chat_count(skipped.len())),
        ..Popup::new(PopupKind::Attention, &lines.join(" "))
    })
}

fn build_replace_screen<'a>(title: &'a str, set: &TabSet) -> ListScreen<'a> {
    let line = format!("It has {} now.", describe_chat_count(set.chats.len()));
    ListScreen {
        close_label: "back",
        ..ListScreen::new(
            title,
            vec![line],
            vec![
                ListEntry::new("Replace it", "with the chats that are open now"),
                ListEntry::new("Pick another name", "nothing changes"),
            ],
        )
    }
}

impl TabHost {
    fn is_cleared(&self, tab: &ChatTab) -> bool {
        let claude_dir = self.launcher_dir.parent().unwrap_or(&self.launcher_dir);
        let chat_id = tab.start.chat_id.as_ref();
        tab.start.kind == TabKind::Own
            && tab.live().is_at_rest()
            && chat_id.is_some_and(|id| has_empty_transcript(claude_dir, id))
    }

    pub(super) fn describe_open_tab(&self, tab: &ChatTab) -> Result<SavedChat, String> {
        let is_empty = tab.has_nothing_to_keep() || self.is_cleared(tab);
        let chat_id = tab.start.chat_id.clone().filter(|_| !is_empty);
        if chat_id.is_none() && !is_empty {
            return Err(format!(
                "Claude did not say which chat {} is",
                tab.find_name()
            ));
        }
        let side_place = self.merged.iter().position(|id| *id == tab.id);
        Ok(SavedChat {
            folder: tab.start.folder.clone(),
            chat_id,
            background_id: tab.start.background_id.clone(),
            is_side_by_side: side_place.is_some(),
            side_place: side_place.unwrap_or(0),
        })
    }

    pub(super) fn list_for_set(&self) -> Result<Vec<SavedChat>, String> {
        let open = self.tabs.iter().filter(|tab| tab.exit.is_none());
        open.map(|tab| {
            let saved = self.describe_open_tab(tab)?;
            Ok(SavedChat {
                background_id: None,
                ..saved
            })
        })
        .collect()
    }

    fn ask_set_name(&self, session: &mut Session, stored: &TabSets) -> Option<String> {
        let lines = [match self.count_open() {
            1 => "1 chat is open. Give it a name.".to_string(),
            count => format!("{count} chats are open. Give them one name."),
        }];
        let mut stage = Stage {
            session,
            colors: &self.colors,
            painter: &self.painter,
            path: String::new(),
        };
        let last_set = stored.find(&self.set_name);
        let mut typed = last_set.map(|set| set.name.clone()).unwrap_or_default();
        loop {
            typed = ask_text(&mut stage, "Save the open tabs", &lines, &typed)?;
            let Some(set) = stored.find(&typed) else {
                return Some(typed);
            };
            let title = format!("Replace {typed}?");
            let end = run_list(&mut stage, &build_replace_screen(&title, set), 0);
            if end == ListEnd::Picked(0) {
                return Some(typed);
            }
        }
    }

    pub fn save_open_tabs(&mut self, session: &mut Session) -> Option<Popup> {
        let refuse = |reason: &str| Some(Popup::new(PopupKind::Problem, reason));
        if self.count_open() == 0 {
            return refuse("No chat is open. Open the chats you want to save first.");
        }
        if let Some(tab) = self.list_open().find(|tab| self.is_in_other_account(tab)) {
            let name = tab.find_name();
            return refuse(&format!(
                "{name} runs with another account. Close it first, then save."
            ));
        }
        let line = "Looking at your open chats...".to_string();
        show_progress(session, &self.colors, &self.painter, line);
        self.learn_from_sessions_now();
        let chats = match self.list_for_set() {
            Ok(chats) => chats,
            Err(reason) => return refuse(&format!("{reason}. Try again in a moment.")),
        };
        let stored = TabSets::load(&self.launcher_dir);
        let name = self.ask_set_name(session, &stored)?;
        let count = chats.len();
        let mut stored = TabSets::load(&self.launcher_dir);
        stored.put(TabSet {
            name: name.clone(),
            saved_ms: jiff::Timestamp::now().as_millisecond(),
            chats,
        });
        if let Err(error) = stored.save(&self.launcher_dir) {
            return refuse(&format!("The tabs were not saved, {error}."));
        }
        log_event(&self.launcher_dir, &format!("tab_set_save count={count}"));
        let text = format!("Saved {} as {name}.", describe_chat_count(count));
        self.set_name = name;
        Some(Popup::new(PopupKind::Done, &text))
    }

    fn find_empty_tab_in(&self, folder: &str, opened: &[(u64, SavedChat)]) -> Option<u64> {
        let is_free = |tab: &&ChatTab| {
            tab.exit.is_none()
                && tab.has_nothing_to_keep()
                && opened.iter().all(|(id, _)| *id != tab.id)
                && is_same_folder(Path::new(&tab.start.folder), Path::new(folder))
        };
        self.tabs.iter().find(is_free).map(|tab| tab.id)
    }

    fn pick_way_to_open(
        &self,
        saved: &SavedChat,
        chats: &[Chat],
        opened: &[(u64, SavedChat)],
    ) -> Result<WayToOpen, Skipped> {
        let Some(chat_id) = &saved.chat_id else {
            let empty = self.find_empty_tab_in(&saved.folder, opened);
            return check_folder(&saved.folder, "A new chat").map(|dir| match empty {
                Some(id) => WayToOpen::Tab(id),
                None => WayToOpen::Start(Outcome::NewChat { dir }),
            });
        };
        let skip = |name: &str, reason| Skipped {
            name: name.to_string(),
            reason,
        };
        let chat = find_saved_chat(chats, saved);
        let ids = chat.map_or_else(|| vec![chat_id], list_chat_ids);
        let is_open = |tab: &&ChatTab| {
            let open_id = tab.start.chat_id.as_ref();
            tab.exit.is_none() && open_id.is_some_and(|id| ids.contains(&id))
        };
        if let Some(tab) = self.tabs.iter().find(is_open) {
            return Ok(WayToOpen::Tab(tab.id));
        }
        let chat = chat.ok_or_else(|| skip("A chat", SkipReason::Gone))?;
        if self.lookup.is_in_other_window(&ids) {
            return Err(skip(&chat.title, SkipReason::OtherWindow));
        }
        let dir = check_folder(&chat.dir, &chat.title)?;
        let id = chat.id.clone();
        Ok(WayToOpen::Start(Outcome::Resume { dir, id }))
    }

    fn open_saved_chat(
        &mut self,
        saved: &SavedChat,
        chats: &[Chat],
        opened: &[(u64, SavedChat)],
    ) -> Result<u64, Skipped> {
        let outcome = match self.pick_way_to_open(saved, chats, opened)? {
            WayToOpen::Tab(id) => return Ok(id),
            WayToOpen::Start(outcome) => outcome,
        };
        let name = find_saved_chat(chats, saved).map_or("A new chat", |chat| &chat.title);
        self.open_with_list(&outcome, chats, true).map_err(|_| {
            log_event(&self.launcher_dir, "error tab_set_open");
            Skipped {
                name: name.to_string(),
                reason: SkipReason::NotStarted,
            }
        })
    }

    pub(super) fn show_side_by_side(&mut self, opened: &[(u64, SavedChat)]) {
        let mut sides: Vec<(usize, u64)> = opened
            .iter()
            .filter(|(_, chat)| chat.is_side_by_side)
            .map(|(id, chat)| (chat.side_place, *id))
            .collect();
        sides.sort_by_key(|(place, _)| *place);
        if sides.len() > 1 {
            self.merged = sides.into_iter().map(|(_, id)| id).collect();
        }
    }

    pub(super) fn arrange_set(&mut self, opened: &[(u64, SavedChat)]) {
        let place = |id: u64| opened.iter().position(|(open, _)| *open == id);
        self.tabs
            .sort_by_key(|tab| place(tab.id).map_or(0, |at| at + 1));
        self.show_side_by_side(opened);
        if let Some((first, _)) = opened.first() {
            self.select(*first);
        }
    }

    pub fn open_tab_set(&mut self, session: &mut Session, set: &TabSet, chats: &[Chat]) -> bool {
        let line = format!("Opening {}...", set.name);
        show_progress(session, &self.colors, &self.painter, line);
        self.learn_from_sessions_now();
        self.set_name.clone_from(&set.name);
        self.open_set_chats(&set.chats, chats)
    }

    pub(super) fn open_set_chats(&mut self, wanted: &[SavedChat], chats: &[Chat]) -> bool {
        if !self.lookup.has_answer() {
            self.next_popup = Some(Popup::new(
                PopupKind::Problem,
                "Claude did not say which chats run already. Try again in a moment.",
            ));
            return false;
        }
        let mut opened: Vec<(u64, SavedChat)> = Vec::new();
        let mut skipped = Vec::new();
        for saved in wanted {
            match self.open_saved_chat(saved, chats, &opened) {
                Ok(id) if opened.iter().any(|(open, _)| *open == id) => {}
                Ok(id) => opened.push((id, saved.clone())),
                Err(problem) => skipped.push(problem),
            }
        }
        self.arrange_set(&opened);
        self.next_popup = describe_skipped(&skipped);
        log_event(
            &self.launcher_dir,
            &format!(
                "tab_set_open opened={} skipped={}",
                opened.len(),
                skipped.len()
            ),
        );
        !opened.is_empty()
    }
}

enum WayToOpen {
    Tab(u64),
    Start(Outcome),
}

fn check_folder(folder: &str, name: &str) -> Result<String, Skipped> {
    let is_usable = Path::new(folder).is_dir() && !has_tab_or_line_break(folder);
    match is_usable {
        true => Ok(folder.to_string()),
        false => Err(Skipped {
            name: name.to_string(),
            reason: SkipReason::NoFolder,
        }),
    }
}

#[cfg(test)]
#[path = "saved_tabs_tests.rs"]
mod tests;
