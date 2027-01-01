use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::background::move_to_background;
use super::bar::{BarTarget, find_bar_target, paint_bar};
use super::close_box::{CloseAnswer, CloseQuestion, ask_about_chats, show_progress};
use super::front::{FrontEnd, NEXT_ACCOUNT_KEY, run_front};
use super::host::TabHost;
use super::keys::{TabCommand, TabKey, pick_command_after_starter, pick_direct_command};
use super::sessions::{list_all_sessions, stop_background_chat};
use super::tab::TabKind;
use crate::features::popups::ClickedCard;
use crate::features::tab_status::hook::TabState;
use crate::profiles::{find_next_account, remember_opened_chat};
use crate::term::input::{BAR_ROW, Input};
use crate::term::session::Session;

const HOME_KEYS: &str = "1-9 chat   l list   n waiting   s split   a save   x close   q quit";
const HOME_KEYS_WITH_ACCOUNT: &str =
    "1-9 chat   l list   n waiting   s split   a save   c switch account   x close   q quit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeStep {
    NotMine,
    Redraw,
    ShowChats,
    AskList,
    AskClose(u64),
    AskSave,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitEnd {
    Home,
    Quit,
}

fn read_home_key(key: &KeyEvent) -> TabKey {
    match key.code {
        KeyCode::Char(letter) => TabKey::Char(letter),
        KeyCode::F(2) => TabKey::Starter,
        KeyCode::Left => TabKey::Left,
        KeyCode::Right => TabKey::Right,
        KeyCode::Esc => TabKey::Escape,
        KeyCode::Modifier(_) => TabKey::Modifier,
        _ => TabKey::Other,
    }
}

pub(super) fn describe_open_chats(open: usize, working: usize) -> String {
    if (open, working) == (1, 1) {
        return "1 chat is open and still working.".to_string();
    }
    let open_text = match open {
        1 => "1 chat is open.".to_string(),
        count => format!("{count} chats are open."),
    };
    match working {
        0 => open_text,
        1 => format!("{open_text} 1 is still working."),
        count => format!("{open_text} {count} are still working."),
    }
}

pub(super) fn warn_about_work(is_working: bool) -> Option<String> {
    is_working.then(|| "In the background, a command that runs right now starts over.".to_string())
}

impl TabHost {
    fn pick_home_command(&mut self, input: &Input) -> Option<TabCommand> {
        let Input::Key(key) = input else {
            return None;
        };
        let tab_key = read_home_key(key);
        if std::mem::take(&mut self.is_after_starter) {
            return pick_command_after_starter(tab_key);
        }
        if tab_key == TabKey::Starter {
            self.is_after_starter = true;
            return Some(TabCommand::WaitForKey);
        }
        let has_only_alt = key.modifiers == KeyModifiers::ALT;
        pick_direct_command(tab_key).filter(|_| has_only_alt)
    }

    fn show_from_home(&mut self, id: Option<u64>) -> HomeStep {
        let Some(id) = id else {
            return HomeStep::Redraw;
        };
        self.select(id);
        HomeStep::ShowChats
    }

    fn click_home_bar(&mut self, col: u16) -> HomeStep {
        match find_bar_target(&self.home_zones, usize::from(col)) {
            Some(BarTarget::Tab(id)) => self.show_from_home(Some(id)),
            Some(BarTarget::Hidden) => HomeStep::AskList,
            Some(BarTarget::Key('F')) => self.take_home_input(&Input::Key(KeyCode::F(2).into())),
            Some(BarTarget::Key(letter)) => {
                self.take_home_input(&Input::Key(KeyCode::Char(letter).into()))
            }
            _ => HomeStep::Redraw,
        }
    }

    fn take_popup_click(&mut self, input: &Input) -> Option<ClickedCard> {
        let Input::Click { col, row } = input else {
            return None;
        };
        self.popups.take_click(usize::from(*col), usize::from(*row))
    }

    fn is_click_off_the_keys(&self, input: &Input) -> bool {
        let Input::Click { col, row } = input else {
            return false;
        };
        let target = find_bar_target(&self.home_zones, usize::from(*col));
        *row != BAR_ROW || !matches!(target, Some(BarTarget::Key(_)))
    }

    fn answer_switch(&mut self) -> HomeStep {
        self.account_switch.press();
        HomeStep::Redraw
    }

    fn take_input_without_tabs(&mut self, input: &Input) -> HomeStep {
        let has_other_account = find_next_account(&self.launcher_dir).is_some();
        if self.account_switch.offer().is_none() && !has_other_account {
            self.is_after_starter = false;
            return HomeStep::NotMine;
        }
        match self.pick_home_command(input) {
            Some(TabCommand::AnswerSwitch) => self.answer_switch(),
            Some(TabCommand::WaitForKey | TabCommand::Cancel) => HomeStep::Redraw,
            _ => HomeStep::NotMine,
        }
    }

    pub fn take_home_input(&mut self, input: &Input) -> HomeStep {
        if self.is_click_off_the_keys(input) {
            self.is_after_starter = false;
        }
        match self.take_popup_click(input) {
            Some(ClickedCard::Message(popup)) => {
                let tab = popup.tab.filter(|id| self.find(*id).is_some());
                return self.show_from_home(tab);
            }
            Some(ClickedCard::Pinned) => return self.answer_switch(),
            None => {}
        }
        if self.tabs.is_empty() {
            return self.take_input_without_tabs(input);
        }
        if let Input::Click { col, row } = input
            && *row == BAR_ROW
        {
            return self.click_home_bar(*col);
        }
        let Some(command) = self.pick_home_command(input) else {
            return HomeStep::NotMine;
        };
        match command {
            TabCommand::Show(index) => self.show_from_home(self.tabs.get(index).map(|tab| tab.id)),
            TabCommand::ShowPrevious | TabCommand::ShowNext => self.show_from_home(self.selected),
            TabCommand::ShowNextWaiting => {
                self.show_from_home(self.find_most_urgent(true).or(self.selected))
            }
            TabCommand::ToggleSplit => {
                self.toggle_split();
                HomeStep::ShowChats
            }
            TabCommand::Close => self.selected.map_or(HomeStep::Redraw, HomeStep::AskClose),
            TabCommand::ShowList => HomeStep::AskList,
            TabCommand::SaveTabs => HomeStep::AskSave,
            TabCommand::Quit => HomeStep::Quit,
            TabCommand::AnswerSwitch => self.answer_switch(),
            TabCommand::ShowHome
            | TabCommand::FocusNextPane
            | TabCommand::WaitForKey
            | TabCommand::Cancel
            | TabCommand::SendStarterKey => HomeStep::Redraw,
        }
    }

    pub fn draw_home_bar(&mut self, session: &mut Session, is_away: bool) {
        if !self.is_on {
            session.hide_bar();
            return;
        }
        for id in self.note_exits() {
            self.remove(id);
        }
        session.write_signals(&self.take_alerts(&[]));
        for tab in &self.tabs {
            let signals = std::mem::take(&mut tab.live().signals);
            session.write_signals(&signals);
        }
        let has_other_account = (self.tabs.is_empty() || self.is_after_starter)
            && find_next_account(&self.launcher_dir).is_some();
        let hint = match (
            self.tabs.is_empty(),
            self.is_after_starter,
            has_other_account,
        ) {
            (true, _, false) => "",
            (true, true, true) => NEXT_ACCOUNT_KEY,
            (false, true, true) => HOME_KEYS_WITH_ACCOUNT,
            (false, true, false) => HOME_KEYS,
            (_, false, _) => "F2 menu",
        };
        let face = self.build_companion_face(is_away);
        let view = self.view_bar(true, &face, hint);
        let bar = paint_bar(&view, session.width(), &self.colors, &self.painter);
        self.home_zones = bar.zones;
        session.show_bar(bar.text);
        session.show_window_signals(self.build_window_signals(true));
    }

    fn list_own_open(&self) -> Vec<u64> {
        self.tabs
            .iter()
            .filter(|tab| tab.exit.is_none() && tab.start.kind == TabKind::Own)
            .map(|tab| tab.id)
            .collect()
    }

    pub(super) fn move_or_close(&mut self, session: &mut Session, id: u64) -> bool {
        let is_empty = self.find(id).is_none_or(|tab| tab.has_nothing_to_keep());
        if is_empty {
            self.remove(id);
            return true;
        }
        let name = self.find(id).map(|tab| tab.find_name()).unwrap_or_default();
        let line = format!("Moving {name} to the background...");
        show_progress(session, &self.colors, &self.painter, line);
        let sessions = list_all_sessions(&self.list_account_dirs());
        let moved = self
            .find_mut(id)
            .map_or(Ok(()), |tab| move_to_background(tab, sessions.as_deref()));
        match moved {
            Ok(()) => {
                self.remove(id);
                true
            }
            Err(reason) => {
                self.notice = Some(format!("{name} stays open, {reason}."));
                self.select(id);
                false
            }
        }
    }

    pub(super) fn ask(
        &self,
        session: &mut Session,
        question: CloseQuestion,
        text: (&str, &[String]),
    ) -> CloseAnswer {
        ask_about_chats(session, &self.colors, &self.painter, question, text)
    }

    fn close_attached(&mut self, session: &mut Session, id: u64) {
        let Some(tab) = self.find(id) else {
            return;
        };
        let name = tab.find_name();
        let state = match tab.live().state {
            TabState::Working => "is working in the background.",
            _ => "is open in the background.",
        };
        let line = format!("It {state} What should happen to it?");
        match self.ask(session, CloseQuestion::BackgroundChat, (&name, &[line])) {
            CloseAnswer::Cancel => {}
            CloseAnswer::Background => self.remove(id),
            CloseAnswer::Stop => self.stop_attached(session, id),
        }
    }

    pub(super) fn stop_attached(&mut self, session: &mut Session, id: u64) {
        let Some(tab) = self.find(id) else {
            return;
        };
        let name = tab.find_name();
        let background_id = tab.start.background_id.clone();
        let account_dir = tab.claude_dir.clone();
        let line = format!("Stopping {name}...");
        show_progress(session, &self.colors, &self.painter, line);
        self.remove(id);
        let is_stopped = background_id.is_some_and(|id| stop_background_chat(&account_dir, &id));
        if !is_stopped {
            self.notice = Some(format!("{name} could not be stopped, it still runs."));
        }
        self.lookup.refresh(self.list_account_dirs());
    }

    pub fn close_with_question(&mut self, session: &mut Session, id: u64) {
        let Some(tab) = self.find(id) else {
            return;
        };
        if tab.exit.is_none() && tab.start.kind == TabKind::Attached {
            self.close_attached(session, id);
            return;
        }
        let is_safe = tab.exit.is_some() || tab.live().is_at_rest();
        if is_safe {
            self.remove(id);
            return;
        }
        let state = match tab.live().state {
            TabState::Working => "is still working",
            TabState::Quiet => "may still be working",
            _ => "waits for your answer",
        };
        let name = tab.find_name();
        let is_working = tab.live().state == TabState::Working;
        let lines: Vec<String> = [format!("It {state}. What should happen to it?")]
            .into_iter()
            .chain(warn_about_work(is_working))
            .collect();
        match self.ask(session, CloseQuestion::OwnChats, (&name, &lines)) {
            CloseAnswer::Cancel => {}
            CloseAnswer::Stop => self.remove(id),
            CloseAnswer::Background => {
                self.move_or_close(session, id);
            }
        }
    }

    pub fn may_quit(&mut self, session: &mut Session) -> bool {
        let open = self.list_own_open();
        if open.is_empty() {
            return true;
        }
        let line = describe_open_chats(open.len(), self.count_working());
        let lines: Vec<String> = ["What should Claude do when you leave?".to_string()]
            .into_iter()
            .chain(warn_about_work(self.count_working() > 0))
            .collect();
        match self.ask(session, CloseQuestion::OwnChats, (&line, &lines)) {
            CloseAnswer::Cancel => false,
            CloseAnswer::Stop => {
                self.tabs.clear();
                true
            }
            CloseAnswer::Background => {
                let moved: Vec<bool> = open
                    .into_iter()
                    .map(|id| self.move_or_close(session, id))
                    .collect();
                !moved.contains(&false)
            }
        }
    }

    pub fn visit_chats(&mut self, session: &mut Session) -> VisitEnd {
        remember_opened_chat();
        while !self.tabs.is_empty() {
            session.pause();
            let end = run_front(self);
            session.resume();
            self.draw_home_bar(session, false);
            match end {
                Ok(FrontEnd::Home) => {
                    self.is_leaving_chats = self.account_switch.has_answer();
                    return VisitEnd::Home;
                }
                Ok(FrontEnd::AskList) => {
                    self.pick_from_list(session);
                }
                Ok(FrontEnd::AskSave) => self.next_popup = self.save_open_tabs(session),
                Ok(FrontEnd::AskClose(id)) => {
                    self.close_with_question(session, id);
                    if self.find(id).is_none() {
                        return VisitEnd::Home;
                    }
                }
                Ok(FrontEnd::AskQuit) => {
                    if self.may_quit(session) {
                        return VisitEnd::Quit;
                    }
                }
                Err(error) => {
                    self.notice = Some(format!("The chat could not be shown, {error}."));
                    return VisitEnd::Home;
                }
            }
        }
        VisitEnd::Home
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quit_question_counts_open_and_working_chats() {
        assert_eq!(describe_open_chats(1, 0), "1 chat is open.");
        assert_eq!(
            describe_open_chats(1, 1),
            "1 chat is open and still working."
        );
        assert_eq!(
            describe_open_chats(3, 1),
            "3 chats are open. 1 is still working."
        );
        assert_eq!(
            describe_open_chats(4, 2),
            "4 chats are open. 2 are still working."
        );
    }
}
