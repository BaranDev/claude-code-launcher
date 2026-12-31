use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use super::background::{MessageBox, read_message_box};
use super::close_box::show_progress;
use super::host::TabHost;
use super::reopen::save_chats;
use super::tab::{ChatTab, TabKind};
use crate::app::find_main_claude_dir;
use crate::features::tab_status::hook::TabState;
use crate::organize::SavedChat;
use crate::profiles::{Profile, Profiles, copy_chat_to};
use crate::term::session::Session;

static CHAT_TO_SHOW: Mutex<Option<String>> = Mutex::new(None);

fn is_ready_to_move(tab: &ChatTab) -> bool {
    let live = tab.live();
    live.is_at_rest() || live.state == TabState::Failed
}

pub(super) fn find_transcript(claude_dir: &Path, chat_id: &str) -> Option<PathBuf> {
    let name = format!("{chat_id}.jsonl");
    fs::read_dir(claude_dir.join("projects"))
        .ok()?
        .flatten()
        .map(|project| project.path().join(&name))
        .find(|transcript| transcript.is_file())
}

pub(super) fn copy_chats(
    chats: &[SavedChat],
    claude_dir: &Path,
    target: &Profile,
) -> Result<(), String> {
    for chat_id in chats.iter().filter_map(|chat| chat.chat_id.as_deref()) {
        let transcript = find_transcript(claude_dir, chat_id)
            .ok_or_else(|| "the file of a chat was not found".to_string())?;
        copy_chat_to(&transcript, target)?;
    }
    Ok(())
}

impl TabHost {
    fn list_own_tabs(&self) -> impl Iterator<Item = &ChatTab> {
        self.list_open()
            .filter(|tab| tab.start.kind == TabKind::Own)
    }

    fn find_busy_chat(&self) -> Option<String> {
        self.list_own_tabs()
            .find(|tab| !is_ready_to_move(tab))
            .map(ChatTab::find_name)
    }

    pub fn follow_account_switch(&mut self) {
        self.account_switch.update(self.find_busy_chat());
        self.popups
            .pin(self.account_switch.build_popup(Instant::now()));
    }

    pub fn select_moved_chat(&mut self) -> bool {
        let wanted = CHAT_TO_SHOW.lock().ok().and_then(|mut chat| chat.take());
        let found = wanted.and_then(|wanted| {
            self.list_own_tabs()
                .find(|tab| tab.start.chat_id.as_ref() == Some(&wanted))
                .map(|tab| tab.id)
        });
        found.is_some_and(|id| {
            self.select(id);
            true
        })
    }

    fn describe_for_move(&self, tab: &ChatTab) -> Result<SavedChat, String> {
        let name = tab.find_name();
        if !is_ready_to_move(tab) {
            return Err(format!("{name} is still working."));
        }
        let saved = self
            .describe_open_tab(tab)
            .map_err(|reason| format!("{reason}."))?;
        if read_message_box(tab) == MessageBox::HasText {
            return Err(format!("{name} has a message you did not send."));
        }
        Ok(saved)
    }

    pub fn move_to_account(
        &mut self,
        session: &mut Session,
        target: &Profile,
    ) -> Result<(), String> {
        let line = format!("Opening {}...", target.name);
        show_progress(session, &self.colors, &self.painter, line);
        if self.has_unnamed_chat() {
            self.learn_from_sessions_now();
        }
        let rules = find_main_claude_dir()
            .map(|main| Profiles::load(&main.join("launcher")))
            .unwrap_or_default();
        let has_own_account =
            |tab: &&ChatTab| rules.find_rule_for(Path::new(&tab.start.folder)).is_some();
        let saved: Vec<SavedChat> = self
            .list_own_tabs()
            .filter(|tab| !has_own_account(tab))
            .map(|tab| self.describe_for_move(tab))
            .collect::<Result<_, _>>()?;
        let claude_dir = self.launcher_dir.parent().unwrap_or(&self.launcher_dir);
        copy_chats(&saved, claude_dir, target).map_err(|reason| format!("Not moved, {reason}."))?;
        save_chats(&target.dir.join("launcher"), &saved)?;
        let shown = self
            .selected
            .and_then(|id| self.find(id)?.start.chat_id.clone())
            .filter(|_| self.is_leaving_chats);
        if let Ok(mut chat) = CHAT_TO_SHOW.lock() {
            *chat = shown;
        }
        self.tabs.clear();
        self.merged.clear();
        self.selected = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chats_are_copied_with_everything_said_in_them() {
        let home = tempfile::tempdir().unwrap();
        let main = home.path().join("main");
        let project = main.join("projects").join("D--app");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("one.jsonl"), "hello\n").unwrap();
        let work = Profile {
            name: "Work".to_string(),
            dir: home.path().join("work"),
        };
        let chat = |id: Option<&str>| SavedChat {
            chat_id: id.map(str::to_string),
            ..SavedChat::default()
        };
        copy_chats(&[chat(Some("one")), chat(None)], &main, &work).unwrap();
        let copy = work.dir.join("projects/D--app/one.jsonl");
        assert_eq!(fs::read_to_string(copy).unwrap(), "hello\n");
        assert!(project.join("one.jsonl").is_file());
        assert!(copy_chats(&[chat(Some("gone"))], &main, &work).is_err());
    }
}
