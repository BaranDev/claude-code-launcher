use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Chat, find_leaf, is_safe_chat_id};
use crate::profiles::own_settings::copy_folder;
use crate::settings::save_toml;

pub const TRASH_DAYS: i64 = 30;
const NOTE: &str = "deleted.toml";

#[derive(Serialize, Deserialize)]
struct TrashNote {
    transcript: PathBuf,
    title: String,
    #[serde(default)]
    dir: String,
    deleted_ms: i64,
    #[serde(default)]
    older_parts: Vec<PathBuf>,
}

struct Part {
    original: PathBuf,
    copy: PathBuf,
}

impl TrashNote {
    fn list_parts(&self, folder: &Path) -> Vec<Part> {
        [&self.transcript]
            .into_iter()
            .chain(&self.older_parts)
            .filter_map(|original| {
                Some(Part {
                    original: original.clone(),
                    copy: folder.join(original.file_name()?),
                })
            })
            .collect()
    }

    fn list_older_ids(&self) -> Vec<String> {
        self.older_parts
            .iter()
            .filter_map(|part| Some(part.file_stem()?.to_str()?.to_string()))
            .collect()
    }
}

fn find_trash_dir(launcher_dir: &Path, id: &str) -> PathBuf {
    launcher_dir.join("trash").join(id)
}

fn move_to_other_drive(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        copy_folder(from, to).inspect_err(|_| {
            let _ = fs::remove_dir_all(to);
        })?;
        let _ = fs::remove_dir_all(from);
        return Ok(());
    }
    let moved = fs::copy(from, to).and_then(|_| fs::remove_file(from));
    moved.inspect_err(|_| {
        let _ = fs::remove_file(to);
    })
}

fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            move_to_other_drive(from, to)
        }
        moved => moved,
    }
}

fn move_pair(from: &Path, to: &Path) -> io::Result<()> {
    let (from_logs, to_logs) = (from.with_extension(""), to.with_extension(""));
    move_path(from, to)?;
    if !from_logs.is_dir() {
        return Ok(());
    }
    move_path(&from_logs, &to_logs).inspect_err(|_| {
        let _ = move_path(to, from);
    })
}

fn move_parts_to_trash(parts: &[Part]) -> io::Result<()> {
    for (index, part) in parts.iter().enumerate() {
        let Err(error) = move_pair(&part.original, &part.copy) else {
            continue;
        };
        for moved in &parts[..index] {
            let _ = move_pair(&moved.copy, &moved.original);
        }
        return Err(error);
    }
    Ok(())
}

pub fn move_to_trash(launcher_dir: &Path, chat: &Chat, now_ms: i64) -> io::Result<()> {
    if !is_safe_chat_id(&chat.id) {
        return Err(io::Error::other("this chat has an unusual id"));
    }
    let folder = find_trash_dir(launcher_dir, &chat.id);
    let note = TrashNote {
        transcript: chat.transcript.clone(),
        title: chat.title.clone(),
        dir: chat.dir.clone(),
        deleted_ms: now_ms,
        older_parts: chat.previous_transcripts.clone(),
    };
    let parts = note.list_parts(&folder);
    let earlier = find_trash_dir(launcher_dir, &format!("{}-{now_ms}", chat.id));
    let has_earlier = parts.iter().any(|part| part.copy.exists());
    if has_earlier {
        fs::rename(&folder, &earlier)?;
    }
    fs::create_dir_all(&folder)?;
    save_toml(&folder, NOTE, &note)?;
    move_parts_to_trash(&parts).inspect_err(|_| {
        let _ = fs::remove_file(folder.join(NOTE));
        let _ = fs::remove_dir(&folder);
        if has_earlier {
            let _ = fs::rename(&earlier, &folder);
        }
    })
}

fn read_note(folder: &Path) -> Option<TrashNote> {
    toml::from_str(&fs::read_to_string(folder.join(NOTE)).ok()?).ok()
}

pub fn list_trashed_chats(launcher_dir: &Path) -> Vec<Chat> {
    let Ok(folders) = fs::read_dir(launcher_dir.join("trash")) else {
        return Vec::new();
    };
    folders
        .flatten()
        .filter_map(|folder| {
            let id = folder.file_name().into_string().ok()?;
            let copy = folder.path().join(format!("{id}.jsonl"));
            let size = fs::metadata(copy).ok()?.len();
            let note = read_note(&folder.path())?;
            Some(Chat {
                id,
                size,
                previous_ids: note.list_older_ids(),
                leaf: find_leaf(&note.dir),
                dir: note.dir,
                title: note.title,
                ts_ms: note.deleted_ms,
                is_in_trash: true,
                ..Chat::default()
            })
        })
        .collect()
}

pub fn has_trashed_copy(launcher_dir: &Path, id: &str) -> bool {
    find_trash_dir(launcher_dir, id).join(NOTE).is_file()
}

pub fn restore_from_trash(launcher_dir: &Path, id: &str) -> io::Result<()> {
    let folder = find_trash_dir(launcher_dir, id);
    let note = read_note(&folder).ok_or_else(|| io::Error::other("the deleted copy is gone"))?;
    let parts: Vec<Part> = note
        .list_parts(&folder)
        .into_iter()
        .filter(|part| part.copy.is_file())
        .collect();
    if parts.iter().any(|part| part.original.exists()) {
        return Err(io::Error::other("this chat already exists again"));
    }
    for part in parts.iter().rev() {
        restore_part(part)?;
    }
    let _ = fs::remove_file(folder.join(NOTE));
    let _ = fs::remove_dir(&folder);
    Ok(())
}

fn restore_part(part: &Part) -> io::Result<()> {
    if let Some(parent) = part.original.parent() {
        fs::create_dir_all(parent)?;
    }
    move_pair(&part.copy, &part.original)?;
    touch(&part.original);
    Ok(())
}

fn touch(path: &Path) {
    let Ok(file) = fs::OpenOptions::new().append(true).open(path) else {
        return;
    };
    let _ = file.set_modified(std::time::SystemTime::now());
}

fn read_modified_ms(folder: &Path) -> i64 {
    let modified = fs::metadata(folder).and_then(|meta| meta.modified());
    let time = modified.map_or(jiff::Timestamp::now(), |time| {
        jiff::Timestamp::try_from(time).unwrap_or_else(|_| jiff::Timestamp::now())
    });
    time.as_millisecond()
}

pub fn empty_old_trash(launcher_dir: &Path, now_ms: i64) {
    let Ok(folders) = fs::read_dir(launcher_dir.join("trash")) else {
        return;
    };
    for folder in folders.flatten() {
        let deleted_ms = read_note(&folder.path())
            .map_or_else(|| read_modified_ms(&folder.path()), |note| note.deleted_ms);
        let is_old = now_ms - deleted_ms > TRASH_DAYS * 86_400_000;
        if is_old {
            let _ = fs::remove_dir_all(folder.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MS: i64 = 86_400_000;

    struct Desk {
        root: tempfile::TempDir,
        chat: Chat,
    }

    fn set_up() -> Desk {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("projects").join("demo");
        fs::create_dir_all(project.join("abc-1").join("subagents")).unwrap();
        fs::write(project.join("abc-1.jsonl"), "the chat").unwrap();
        fs::write(project.join("abc-1").join("subagents").join("x"), "log").unwrap();
        fs::write(project.join("other.jsonl"), "another chat").unwrap();
        let chat = Chat {
            id: "abc-1".to_string(),
            title: "Fix login".to_string(),
            transcript: project.join("abc-1.jsonl"),
            ..Chat::default()
        };
        Desk { root, chat }
    }

    fn find_title(launcher_dir: &Path) -> Option<String> {
        let chat = list_trashed_chats(launcher_dir).pop()?;
        Some(chat.title)
    }

    #[test]
    fn a_chat_that_came_back_can_be_deleted_again() {
        let desk = set_up();
        let (launcher, transcript) = (desk.root.path().join("launcher"), &desk.chat.transcript);
        move_to_trash(&launcher, &desk.chat, DAY_MS).unwrap();
        fs::write(transcript, "the chat and more").unwrap();
        move_to_trash(&launcher, &desk.chat, 2 * DAY_MS).unwrap();
        assert!(!transcript.exists());
        assert_eq!(list_trashed_chats(&launcher).len(), 1);
        let earlier = launcher.join("trash").join(format!("abc-1-{}", 2 * DAY_MS));
        let kept = fs::read_to_string(earlier.join("abc-1.jsonl")).unwrap();
        assert_eq!(kept, "the chat");
        restore_from_trash(&launcher, "abc-1").unwrap();
        assert_eq!(fs::read_to_string(transcript).unwrap(), "the chat and more");
        empty_old_trash(&launcher, (TRASH_DAYS + 3) * DAY_MS);
        assert!(!earlier.exists());
    }

    #[test]
    fn a_move_to_another_drive_leaves_nothing_behind() {
        let desk = set_up();
        let (from, to) = (&desk.chat.transcript, desk.root.path().join("moved.jsonl"));
        move_to_other_drive(from, &to).unwrap();
        move_to_other_drive(&from.with_extension(""), &to.with_extension("")).unwrap();
        assert!(!from.exists() && !from.with_extension("").exists());
        assert_eq!(fs::read_to_string(&to).unwrap(), "the chat");
        let log = to.with_extension("").join("subagents").join("x");
        assert_eq!(fs::read_to_string(log).unwrap(), "log");
        assert!(move_to_other_drive(from, &desk.root.path().join("none")).is_err());
    }

    fn add_older_part(desk: &mut Desk) -> PathBuf {
        let older = desk.chat.transcript.with_file_name("old-1.jsonl");
        fs::write(&older, "the start").unwrap();
        desk.chat.previous_ids = vec!["old-1".to_string()];
        desk.chat.previous_transcripts = vec![older.clone()];
        older
    }

    #[test]
    fn a_chat_sent_to_the_background_moves_and_returns_with_its_older_part() {
        let mut desk = set_up();
        let older = add_older_part(&mut desk);
        let launcher = desk.root.path().join("launcher");
        move_to_trash(&launcher, &desk.chat, 0).unwrap();
        assert!(!older.exists());
        assert_eq!(list_trashed_chats(&launcher)[0].previous_ids, ["old-1"]);
        restore_from_trash(&launcher, "abc-1").unwrap();
        assert_eq!(fs::read_to_string(&older).unwrap(), "the start");
        assert_eq!(
            fs::read_to_string(&desk.chat.transcript).unwrap(),
            "the chat"
        );
        assert!(!launcher.join("trash").join("abc-1").exists());
    }

    #[test]
    fn a_part_that_cannot_move_puts_the_others_back() {
        let mut desk = set_up();
        let older = add_older_part(&mut desk);
        fs::remove_file(&older).unwrap();
        let launcher = desk.root.path().join("launcher");
        assert!(move_to_trash(&launcher, &desk.chat, 0).is_err());
        assert_eq!(
            fs::read_to_string(&desk.chat.transcript).unwrap(),
            "the chat"
        );
        assert!(list_trashed_chats(&launcher).is_empty());
    }

    #[test]
    fn a_deleted_chat_comes_back_with_its_helper_logs() {
        let desk = set_up();
        let launcher = desk.root.path().join("launcher");
        move_to_trash(&launcher, &desk.chat, 0).unwrap();
        assert!(!desk.chat.transcript.exists());
        assert!(!desk.chat.transcript.with_extension("").exists());
        assert_eq!(find_title(&launcher).as_deref(), Some("Fix login"));
        restore_from_trash(&launcher, "abc-1").unwrap();
        assert_eq!(
            fs::read_to_string(&desk.chat.transcript).unwrap(),
            "the chat"
        );
        let log = desk
            .chat
            .transcript
            .with_extension("")
            .join("subagents")
            .join("x");
        assert_eq!(fs::read_to_string(log).unwrap(), "log");
        assert_eq!(find_title(&launcher), None);
    }

    #[test]
    fn other_chats_in_the_folder_stay() {
        let desk = set_up();
        move_to_trash(&desk.root.path().join("launcher"), &desk.chat, 0).unwrap();
        assert!(desk.chat.transcript.with_file_name("other.jsonl").is_file());
    }

    #[test]
    fn restoring_never_overwrites_a_chat_that_exists() {
        let desk = set_up();
        let launcher = desk.root.path().join("launcher");
        move_to_trash(&launcher, &desk.chat, 0).unwrap();
        fs::write(&desk.chat.transcript, "newer").unwrap();
        assert!(restore_from_trash(&launcher, "abc-1").is_err());
        assert_eq!(fs::read_to_string(&desk.chat.transcript).unwrap(), "newer");
    }

    #[test]
    fn a_chat_that_cannot_be_moved_leaves_no_trash_behind() {
        let desk = set_up();
        let launcher = desk.root.path().join("launcher");
        fs::remove_file(&desk.chat.transcript).unwrap();
        assert!(move_to_trash(&launcher, &desk.chat, 0).is_err());
        assert!(!launcher.join("trash").join("abc-1").exists());
    }

    #[test]
    fn an_id_with_a_path_in_it_is_refused() {
        let mut desk = set_up();
        desk.chat.id = "..\\..\\x".to_string();
        assert!(move_to_trash(desk.root.path(), &desk.chat, 0).is_err());
        assert!(desk.chat.transcript.exists());
    }

    #[test]
    fn only_trash_older_than_30_days_is_emptied() {
        let desk = set_up();
        let launcher = desk.root.path().join("launcher");
        move_to_trash(&launcher, &desk.chat, 0).unwrap();
        empty_old_trash(&launcher, 30 * DAY_MS);
        assert!(find_title(&launcher).is_some());
        empty_old_trash(&launcher, 31 * DAY_MS);
        assert!(find_title(&launcher).is_none());
    }
}
