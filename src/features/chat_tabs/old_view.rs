use super::close_box::{CloseAnswer, CloseQuestion};
use super::home::{describe_open_chats, warn_about_work};
use super::host::TabHost;
use super::open::{list_chat_ids, pick_resumed_part};
use super::sessions::list_sessions;
use super::tab::TabKind;
use crate::chats::Chat;
use crate::features::picker::Outcome;
use crate::term::session::Session;

impl TabHost {
    pub fn was_ever_on(&self) -> bool {
        self.launcher_dir.join("chat-tab-hooks.json").is_file()
    }

    pub fn follow_background(&self, outcome: Outcome, chats: &[Chat]) -> Outcome {
        let Outcome::Resume { dir, id } = &outcome else {
            return outcome;
        };
        let chat = chats.iter().find(|chat| &chat.id == id);
        let background_id = chat
            .filter(|_| self.was_ever_on())
            .filter(|chat| self.lookup.may_be_in_background(&list_chat_ids(chat)))
            .and_then(|chat| self.find_attach_id(chat));
        match background_id {
            Some(background_id) => Outcome::Attach {
                dir: dir.clone(),
                id: id.clone(),
                background_id,
            },
            None => chat
                .and_then(|chat| pick_resumed_part(&outcome, chat))
                .unwrap_or(outcome),
        }
    }

    pub fn leave_new_view(&mut self, session: &mut Session) -> bool {
        let open: Vec<(u64, TabKind)> = self
            .tabs
            .iter()
            .filter(|tab| tab.exit.is_none())
            .map(|tab| (tab.id, tab.start.kind))
            .collect();
        let title = describe_open_chats(open.len(), self.count_working());
        let line = "The old view shows one chat at a time, so close them first.".to_string();
        let lines: Vec<String> = [line]
            .into_iter()
            .chain(warn_about_work(self.count_working() > 0))
            .collect();
        let answer = match open.is_empty() {
            true => CloseAnswer::Stop,
            false => self.ask(session, CloseQuestion::OwnChats, (&title, &lines)),
        };
        if answer == CloseAnswer::Cancel {
            return false;
        }
        for (id, kind) in open {
            match (answer, kind) {
                (CloseAnswer::Stop, TabKind::Attached) => self.stop_attached(session, id),
                (CloseAnswer::Background, TabKind::Own) => {
                    self.move_or_close(session, id);
                }
                _ => self.remove(id),
            }
        }
        if self.count_open() > 0 {
            return false;
        }
        let search_path = std::env::var_os("PATH").unwrap_or_default();
        self.lookup.remember(list_sessions(&search_path));
        self.tabs.clear();
        self.merged.clear();
        self.selected = None;
        true
    }
}
