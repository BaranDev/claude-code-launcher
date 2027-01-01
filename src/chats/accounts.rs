use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::index::{IndexProgress, load_deleted_chats, load_indexed_chats};
use super::retention::{mark_expiring_chats, read_keep_limit};
use super::trash::{has_trashed_copy, move_to_trash, restore_from_trash};
use super::{Chat, UNTITLED, find_transcript, find_transcripts, pick_title};
use crate::profiles::{Profile, copy_chat_to, find_account_name, list_launcher_dirs};

fn find_claude_dir(launcher_dir: &Path) -> &Path {
    launcher_dir.parent().unwrap_or(launcher_dir)
}

fn list_parts(chat: &Chat) -> Vec<(String, PathBuf)> {
    let older = chat.previous_ids.iter().enumerate().map(|(index, id)| {
        let transcript = chat.previous_transcripts.get(index).cloned();
        (id.clone(), transcript.unwrap_or_default())
    });
    std::iter::once((chat.id.clone(), chat.transcript.clone()))
        .chain(older)
        .collect()
}

fn take_in(newest: &mut Chat, other: Chat) {
    let is_named_by_prompt = newest.title == pick_title(None, &newest.prompts);
    if is_named_by_prompt && other.title != UNTITLED {
        newest.title.clone_from(&other.title);
    }
    for (id, transcript) in list_parts(&other) {
        if id != newest.id && !newest.previous_ids.contains(&id) {
            newest.previous_ids.push(id);
            newest.previous_transcripts.push(transcript);
        }
    }
    if newest.dir.is_empty() {
        newest.dir = other.dir;
        newest.leaf = other.leaf;
    }
    newest.prompts.extend(other.prompts);
    newest.prompts_lower.extend(other.prompts_lower);
    newest.count += other.count;
    newest.ts_ms = newest.ts_ms.max(other.ts_ms);
    newest.branch = newest.branch.take().or(other.branch);
    newest.model = newest.model.take().or(other.model);
}

pub(super) fn merge_accounts(mut lists: Vec<Vec<Chat>>) -> Vec<Chat> {
    if lists.len() < 2 {
        return lists.pop().unwrap_or_default();
    }
    let mut all: Vec<Chat> = lists.into_iter().flatten().collect();
    all.sort_by_key(|chat| Reverse((chat.is_in_trash, chat.modified_ms, chat.size)));
    let mut kept: Vec<Chat> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for chat in all {
        let place = std::iter::once(&chat.id)
            .chain(&chat.previous_ids)
            .chain(&chat.continued_in)
            .find_map(|id| places.get(id).copied());
        let place = match place {
            Some(place) => {
                take_in(&mut kept[place], chat);
                place
            }
            None => {
                kept.push(chat);
                kept.len() - 1
            }
        };
        for (id, _) in list_parts(&kept[place]) {
            places.insert(id, place);
        }
    }
    kept.sort_by_key(|chat| Reverse(chat.ts_ms));
    kept
}

pub(super) fn load_every_account(
    launcher_dir: &Path,
    cache_dir: &Path,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let own = load_indexed_chats(find_claude_dir(launcher_dir), cache_dir, progress);
    let others = list_launcher_dirs(launcher_dir).into_iter().skip(1);
    let others = others.map(|other| {
        let unseen = IndexProgress::default();
        load_indexed_chats(find_claude_dir(&other), &other.join("cache"), &unseen)
    });
    merge_accounts(std::iter::once(own).chain(others).collect())
}

pub fn mark_expiring_by_account(chats: &mut [Chat], launcher_dir: &Path, now_ms: i64) {
    let launcher_dirs = list_launcher_dirs(launcher_dir);
    let is_alone = launcher_dirs.len() == 1;
    for other in &launcher_dirs {
        let claude_dir = find_claude_dir(other);
        let chats = chats.iter_mut();
        let own = chats.filter(|chat| is_alone || chat.transcript.starts_with(claude_dir));
        mark_expiring_chats(own, read_keep_limit(claude_dir).days, now_ms);
    }
}

pub fn load_deleted_everywhere(launcher_dir: &Path) -> Vec<Chat> {
    let launcher_dirs = list_launcher_dirs(launcher_dir);
    let alive: HashSet<String> = launcher_dirs
        .iter()
        .flat_map(|other| find_transcripts(find_claude_dir(other)).into_keys())
        .collect();
    let lists = launcher_dirs
        .iter()
        .map(|other| load_deleted_chats(find_claude_dir(other), &other.join("cache"), other))
        .collect();
    let mut deleted = merge_accounts(lists);
    deleted.retain(|chat| !chat.is_gone || !alive.contains(&chat.id));
    deleted
}

fn find_copy_in(chat: &Chat, claude_dir: &Path) -> Option<Chat> {
    let mut parts = list_parts(chat).into_iter().filter_map(|(id, transcript)| {
        let folder = transcript.parent()?.file_name()?;
        let copy = claude_dir
            .join("projects")
            .join(folder)
            .join(transcript.file_name()?);
        copy.is_file().then_some((id, copy))
    });
    let (id, transcript) = parts.next()?;
    let (previous_ids, previous_transcripts) = parts.unzip();
    Some(Chat {
        id,
        transcript,
        previous_ids,
        previous_transcripts,
        title: chat.title.clone(),
        dir: chat.dir.clone(),
        ..Chat::default()
    })
}

pub(super) fn trash_copies(launcher_dirs: &[PathBuf], chat: &Chat, now_ms: i64) -> io::Result<()> {
    let mut trashed: Vec<(&PathBuf, String)> = Vec::new();
    for launcher_dir in launcher_dirs {
        let Some(copy) = find_copy_in(chat, find_claude_dir(launcher_dir)) else {
            continue;
        };
        if let Err(error) = move_to_trash(launcher_dir, &copy, now_ms) {
            for (launcher_dir, id) in trashed {
                let _ = restore_from_trash(launcher_dir, &id);
            }
            return Err(error);
        }
        trashed.push((launcher_dir, copy.id));
    }
    match trashed.is_empty() {
        true => Err(io::Error::other("its file is gone")),
        false => Ok(()),
    }
}

pub fn trash_everywhere(launcher_dir: &Path, chat: &Chat, now_ms: i64) -> io::Result<()> {
    match list_launcher_dirs(launcher_dir).as_slice() {
        [_] => move_to_trash(launcher_dir, chat, now_ms),
        launcher_dirs => trash_copies(launcher_dirs, chat, now_ms),
    }
}

pub(super) fn restore_copies(launcher_dirs: &[PathBuf], chat: &Chat) -> io::Result<()> {
    let mut is_restored = false;
    for launcher_dir in launcher_dirs {
        for id in std::iter::once(&chat.id).chain(&chat.previous_ids) {
            if has_trashed_copy(launcher_dir, id) {
                restore_from_trash(launcher_dir, id)?;
                is_restored = true;
            }
        }
    }
    match is_restored {
        true => Ok(()),
        false => Err(io::Error::other("the deleted copy is gone")),
    }
}

pub fn restore_everywhere(launcher_dir: &Path, chat: &Chat) -> io::Result<()> {
    restore_copies(&list_launcher_dirs(launcher_dir), chat)
}

fn read_age(transcript: &Path) -> (Option<SystemTime>, u64) {
    fs::metadata(transcript).map_or((None, 0), |meta| (meta.modified().ok(), meta.len()))
}

pub(super) fn find_newest_copy<'a>(
    launcher_dirs: &'a [PathBuf],
    id: &str,
) -> Option<(&'a PathBuf, PathBuf)> {
    let own_last = launcher_dirs.iter().rev();
    own_last
        .filter_map(|other| Some((other, find_transcript(find_claude_dir(other), id)?)))
        .max_by_key(|(_, transcript)| read_age(transcript))
}

pub fn bring_chat_here(launcher_dir: &Path, id: &str) -> Result<(), String> {
    let launcher_dirs = list_launcher_dirs(launcher_dir);
    if launcher_dirs.len() == 1 {
        return Ok(());
    }
    let Some((owner, transcript)) = find_newest_copy(&launcher_dirs, id) else {
        return Ok(());
    };
    if owner == launcher_dir {
        return Ok(());
    }
    let here = Profile {
        name: find_account_name(owner),
        dir: find_claude_dir(launcher_dir).to_path_buf(),
    };
    copy_chat_to(&transcript, &here)
}

#[cfg(test)]
#[path = "accounts_tests.rs"]
mod tests;
