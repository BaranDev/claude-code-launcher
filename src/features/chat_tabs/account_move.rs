use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::background::{MessageBox, read_message_box};
use super::host::TabHost;
use super::tab::{ChatTab, TabKind};
use crate::app::find_main_claude_dir;
use crate::features::account_switch::AccountSwitch;
use crate::features::picker::Outcome;
use crate::features::popups::{Popup, PopupKind};
use crate::log::log_event;
use crate::profiles::{
    AtLimit, Profile, Profiles, copy_chat_to, find_open_name, has_left_at_limit, list_account_dirs,
    turn_off_auto_switch,
};

thread_local! {
    static CARRIED: RefCell<Option<TabHost>> = const { RefCell::new(None) };
}

pub fn carry_tabs(host: TabHost) {
    CARRIED.with(|carried| *carried.borrow_mut() = Some(host));
}

pub fn has_carried_tabs() -> bool {
    CARRIED.with(|carried| carried.borrow().is_some())
}

pub fn take_carried_tabs(launcher_dir: &Path) -> Option<TabHost> {
    let mut host = CARRIED.with(|carried| carried.borrow_mut().take())?;
    host.launcher_dir = launcher_dir.to_path_buf();
    host.account_switch = AccountSwitch::new(launcher_dir);
    host.popups.pin(None);
    host.popups.show(Popup {
        title: find_open_name(launcher_dir),
        ..Popup::new(PopupKind::Done, "is open now")
    });
    Some(host)
}

fn find_transcript(claude_dir: &Path, chat_id: &str) -> Option<PathBuf> {
    let name = format!("{chat_id}.jsonl");
    fs::read_dir(claude_dir.join("projects"))
        .ok()?
        .flatten()
        .map(|project| project.path().join(&name))
        .find(|transcript| transcript.is_file())
}

fn load_profiles() -> Profiles {
    find_main_claude_dir()
        .map(|main| Profiles::load(&main.join("launcher")))
        .unwrap_or_default()
}

fn may_follow(profiles: &Profiles, folder: &str) -> bool {
    let is_wanted = profiles.at_limit == AtLimit::Switch || has_left_at_limit();
    is_wanted && profiles.find_rule_for(Path::new(folder)).is_none()
}

impl TabHost {
    pub(super) fn find_account_dir(&self) -> &Path {
        self.launcher_dir.parent().unwrap_or(&self.launcher_dir)
    }

    pub(super) fn list_account_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = list_account_dirs(&self.launcher_dir);
        for tab in &self.tabs {
            if !dirs.contains(&tab.claude_dir) {
                dirs.push(tab.claude_dir.clone());
            }
        }
        dirs
    }

    pub(super) fn is_in_other_account(&self, tab: &ChatTab) -> bool {
        tab.claude_dir != self.find_account_dir()
    }

    pub fn follow_account_switch(&mut self) {
        self.account_switch.update();
        if self.account_switch.take_stop() {
            self.turn_off_auto_switch();
        }
        self.popups
            .pin(self.account_switch.build_popup(Instant::now()));
    }

    fn turn_off_auto_switch(&mut self) {
        let popup = match turn_off_auto_switch() {
            Ok(()) => Popup::new(
                PopupKind::Done,
                "is off. Turn it on again in Ctrl+O under Accounts.",
            ),
            Err(reason) => Popup::new(PopupKind::Problem, &format!("is still on, {reason}.")),
        };
        self.popups.show(Popup {
            title: "Auto switch".to_string(),
            ..popup
        });
        log_event(&self.launcher_dir, "auto_switch off");
    }

    fn find_stopped_chat(&self) -> Option<u64> {
        self.list_open()
            .filter(|tab| tab.has_hit_limit && tab.start.kind == TabKind::Own)
            .find(|tab| self.is_in_other_account(tab))
            .map(|tab| tab.id)
    }

    pub fn bring_stopped_chat(&mut self) -> bool {
        let Some(id) = self.find_stopped_chat() else {
            return false;
        };
        let Some(tab) = self.find_mut(id) else {
            return false;
        };
        tab.has_hit_limit = false;
        let (name, folder) = (tab.find_name(), tab.start.folder.clone());
        let profiles = load_profiles();
        if !may_follow(&profiles, &folder) {
            return false;
        }
        let account = profiles.find_name_of(self.find_account_dir());
        let popup = match self.reopen_in_open_account(id) {
            Ok(()) => Popup::new(PopupKind::Done, &format!("It goes on with {account}.")),
            Err(reason) => Popup::new(
                PopupKind::Problem,
                &format!("It stays with its old account, {reason}."),
            ),
        };
        self.popups.show(Popup {
            title: name,
            ..popup
        });
        true
    }

    fn reopen_in_open_account(&mut self, id: u64) -> Result<(), String> {
        self.learn_from_sessions_now();
        let tab = self.find(id).ok_or("the tab is gone")?;
        let (name, dir) = (tab.find_name(), tab.start.folder.clone());
        let chat_id = tab
            .start
            .chat_id
            .clone()
            .ok_or("Claude did not say which chat it is")?;
        let transcript =
            find_transcript(&tab.claude_dir, &chat_id).ok_or("its file was not found")?;
        if read_message_box(tab) == MessageBox::HasText {
            return Err("it has a message you did not send".to_string());
        }
        let account = Profile {
            name: "the open account".to_string(),
            dir: self.find_account_dir().to_path_buf(),
        };
        copy_chat_to(&transcript, &account)?;
        let selected = self.selected;
        let outcome = Outcome::Resume { dir, id: chat_id };
        let new_id = self.open_with_list(&outcome, &[], true)?;
        self.take_place_of(id, new_id, name);
        if selected != Some(id) {
            self.selected = selected;
        }
        log_event(&self.launcher_dir, "tab_moved reason=limit");
        Ok(())
    }

    fn take_place_of(&mut self, old: u64, new: u64, name: String) {
        if let Some(tab) = self.find_mut(new) {
            tab.start.title = name;
        }
        for member in self.merged.iter_mut().filter(|member| **member == old) {
            *member = new;
        }
        let place = |host: &TabHost, id| host.tabs.iter().position(|tab| tab.id == id);
        let (Some(from), Some(to)) = (place(self, new), place(self, old)) else {
            return;
        };
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.remove(old);
    }
}
