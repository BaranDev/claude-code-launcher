use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use crossterm::event;

use crate::chats::{Chat, load_chats};
use crate::features::intro::{ChatLoad, play_intro};
use crate::features::outro::play_outro;
use crate::features::picker::{Outcome, load_header_images, run_picker};
use crate::settings::Settings;
use crate::skin::{Skin, load_active_skin};
use crate::term::detect_caps;
use crate::term::session::Session;

const CHAT_LIMIT: usize = 50;

struct Folders {
    claude: PathBuf,
    launcher: PathBuf,
    cache: PathBuf,
}

fn read_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn find_home_dir() -> PathBuf {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    read_env(variable).map(PathBuf::from).unwrap_or_default()
}

fn find_folders() -> Folders {
    let claude = find_home_dir().join(".claude");
    let launcher = claude.join("launcher");
    let cache = launcher.join("cache");
    Folders {
        claude,
        launcher,
        cache,
    }
}

fn find_display_name() -> String {
    let variable = if cfg!(windows) { "USERNAME" } else { "USER" };
    read_env("CLAUDE_LAUNCHER_NAME")
        .or_else(|| read_env(variable))
        .unwrap_or_else(|| "there".to_string())
}

fn start_chat_loading(claude_dir: &Path) -> Receiver<Vec<Chat>> {
    let (sender, receiver) = mpsc::channel();
    let claude_dir = claude_dir.to_path_buf();
    thread::spawn(move || {
        let _ = sender.send(load_chats(&claude_dir, CHAT_LIMIT));
    });
    receiver
}

fn collect_chats(load: ChatLoad, receiver: &Receiver<Vec<Chat>>) -> Vec<Chat> {
    match load {
        ChatLoad::Loaded(chats) => chats,
        ChatLoad::Pending => receiver.recv().unwrap_or_default(),
        ChatLoad::Lost => Vec::new(),
    }
}

fn drain_pending_input() {
    while event::poll(Duration::ZERO).unwrap_or(false) {
        if event::read().is_err() {
            return;
        }
    }
}

fn describe_outro(outcome: &Outcome, chats: &[Chat]) -> Option<(&'static str, String)> {
    match outcome {
        Outcome::Resume { dir, id } => {
            let title = chats
                .iter()
                .find(|chat| &chat.id == id)
                .map_or_else(|| dir.clone(), |chat| chat.title.clone());
            Some(("resuming", title))
        }
        Outcome::NewChat { dir } => Some(("new chat in", dir.clone())),
        Outcome::Leave => None,
    }
}

fn play_intro_when_enabled(
    session: &mut Session,
    skin: &Skin,
    receiver: &Receiver<Vec<Chat>>,
    name: &str,
    folders: &Folders,
    has_animations: bool,
) -> Vec<Chat> {
    let load = match has_animations {
        true => play_intro(session, skin, receiver, name, &folders.cache),
        false => ChatLoad::Pending,
    };
    collect_chats(load, receiver)
}

fn run_session(mut session: Session, settings: &mut Settings, folders: &Folders) -> Outcome {
    let (skin, _issues) = load_active_skin(&skin_name(settings), &folders.launcher);
    let name = find_display_name();
    let receiver = start_chat_loading(&folders.claude);
    let has_animations = settings.animations;
    let chats = play_intro_when_enabled(
        &mut session,
        &skin,
        &receiver,
        &name,
        folders,
        has_animations,
    );
    let (images, _image_issues) = load_header_images(&skin, session.caps.colors, &folders.cache);
    let mut animations = settings.animations;
    let outcome = run_picker(&mut session, &chats, &skin, &images, &mut animations, &name);
    if animations != settings.animations {
        settings.animations = animations;
        let _ = settings.save(&folders.launcher);
    }
    if let Some((label, title)) = describe_outro(&outcome, &chats).filter(|_| animations) {
        play_outro(&mut session, label, &title, &skin, &images);
    }
    drain_pending_input();
    outcome
}

fn skin_name(settings: &Settings) -> String {
    read_env("CLAUDE_LAUNCHER_SKIN").unwrap_or_else(|| settings.skin.clone())
}

pub fn run() -> Outcome {
    let caps = detect_caps(&|name| std::env::var(name).ok(), cfg!(windows));
    let folders = find_folders();
    let mut settings = Settings::load(&folders.launcher, &folders.claude);
    match Session::open(caps) {
        Ok(session) => run_session(session, &mut settings, &folders),
        Err(error) => {
            eprintln!("claude-launcher: no terminal available ({error})");
            Outcome::Leave
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str, title: &str) -> Chat {
        Chat {
            id: id.to_string(),
            dir: "/x".to_string(),
            leaf: "x".to_string(),
            ts_ms: 0,
            title: title.to_string(),
            branch: None,
            model: None,
            size: 0,
            count: 0,
            prompts: Vec::new(),
            prompts_lower: Vec::new(),
        }
    }

    #[test]
    fn outro_describes_resume_with_the_chat_title() {
        let outcome = Outcome::Resume {
            dir: "/x".into(),
            id: "b".into(),
        };
        let chats = [chat("a", "first"), chat("b", "second")];
        assert_eq!(
            describe_outro(&outcome, &chats),
            Some(("resuming", "second".to_string()))
        );
    }

    #[test]
    fn outro_describes_new_chat_and_skips_leave() {
        let new_chat = Outcome::NewChat { dir: "/tmp".into() };
        assert_eq!(
            describe_outro(&new_chat, &[]),
            Some(("new chat in", "/tmp".to_string()))
        );
        assert_eq!(describe_outro(&Outcome::Leave, &[]), None);
    }

    #[test]
    fn lost_chat_load_gives_an_empty_list() {
        let (_sender, receiver) = mpsc::channel();
        assert!(collect_chats(ChatLoad::Lost, &receiver).is_empty());
    }

    #[test]
    fn pending_chat_load_waits_for_the_thread() {
        let (sender, receiver) = mpsc::channel();
        sender.send(vec![chat("a", "first")]).unwrap();
        assert_eq!(collect_chats(ChatLoad::Pending, &receiver).len(), 1);
    }
}
