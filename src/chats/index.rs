use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::{
    Chat, HistoryLine, collapse_whitespace, extract_session_id, find_leaf, find_transcripts,
    pick_title, read_transcript_tail,
};
use crate::text;

const INDEX_FILE: &str = "chat-index.json";
const INDEX_VERSION: u32 = 1;

#[derive(Default)]
pub struct IndexProgress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

#[derive(Serialize, Deserialize)]
struct IndexFile {
    version: u32,
    history_offset: u64,
    entries: BTreeMap<String, IndexEntry>,
}

#[derive(Serialize, Deserialize, Default)]
struct IndexEntry {
    dir: String,
    ts_ms: i64,
    count: usize,
    prompts_in_file_order: Vec<String>,
    tail_title: Option<String>,
    branch: Option<String>,
    model: Option<String>,
    transcript_size: u64,
    transcript_modified_ms: i64,
}

pub fn load_indexed_chats(
    claude_dir: &Path,
    cache_dir: &Path,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let transcripts = find_transcripts(claude_dir);
    let history = claude_dir.join("history.jsonl");
    let mut index = read_index(&cache_dir.join(INDEX_FILE));
    let saved_offset = index.history_offset;
    if history_length(&history) < index.history_offset {
        index = empty_index();
    }
    let was_indexed: HashSet<String> = index.entries.keys().cloned().collect();
    fold_new_history(&history, &mut index);
    let stale = stale_session_ids(&index, &transcripts, &was_indexed);
    refresh_entries(&mut index, &transcripts, &stale, progress);
    if index.history_offset != saved_offset || !stale.is_empty() {
        save_index(cache_dir, &index);
    }
    build_chats(index, &transcripts)
}

fn empty_index() -> IndexFile {
    IndexFile {
        version: INDEX_VERSION,
        history_offset: 0,
        entries: BTreeMap::new(),
    }
}

fn read_index(path: &Path) -> IndexFile {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<IndexFile>(&bytes).ok())
        .filter(|index| index.version == INDEX_VERSION)
        .unwrap_or_else(empty_index)
}

fn save_index(cache_dir: &Path, index: &IndexFile) {
    let Ok(bytes) = serde_json::to_vec(index) else {
        return;
    };
    let _ = fs::create_dir_all(cache_dir);
    let temp = cache_dir.join(format!("{INDEX_FILE}.tmp"));
    let Ok(()) = fs::write(&temp, bytes) else {
        return;
    };
    let _ = fs::rename(&temp, cache_dir.join(INDEX_FILE));
}

fn history_length(history: &Path) -> u64 {
    fs::metadata(history)
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

fn fold_new_history(history: &Path, index: &mut IndexFile) {
    let Ok(mut file) = fs::File::open(history) else {
        return;
    };
    if file.seek(SeekFrom::Start(index.history_offset)).is_err() {
        return;
    }
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).is_err() || !is_complete_line(&line) {
            return;
        }
        index.history_offset += line.len() as u64;
        let text = String::from_utf8_lossy(&line);
        fold_history_line(index, text.trim_end());
    }
}

fn is_complete_line(line: &[u8]) -> bool {
    line.ends_with(b"\n")
        || (!line.is_empty() && serde_json::from_slice::<serde_json::Value>(line).is_ok())
}

fn fold_history_line(index: &mut IndexFile, line: &str) {
    let Some(id) = extract_session_id(line) else {
        return;
    };
    let Ok(history) = serde_json::from_str::<HistoryLine>(line) else {
        return;
    };
    let entry = index.entries.entry(id.to_string()).or_default();
    entry.dir = history.project.unwrap_or_default();
    entry.ts_ms = history.timestamp.unwrap_or(0);
    entry.count += 1;
    let prompt = collapse_whitespace(history.display.as_deref().unwrap_or(""));
    if !prompt.is_empty() {
        entry.prompts_in_file_order.push(prompt);
    }
}

fn stale_session_ids(
    index: &IndexFile,
    transcripts: &HashMap<String, PathBuf>,
    was_indexed: &HashSet<String>,
) -> Vec<String> {
    index
        .entries
        .iter()
        .filter_map(|(id, entry)| {
            transcripts
                .get(id)
                .map(|transcript| (id, entry, transcript))
        })
        .filter(|(id, entry, transcript)| {
            is_entry_stale(entry, was_indexed.contains(*id), transcript)
        })
        .map(|(id, _, _)| id.clone())
        .collect()
}

fn is_entry_stale(entry: &IndexEntry, was_indexed: bool, transcript: &Path) -> bool {
    if !was_indexed {
        return true;
    }
    stat_transcript(transcript) != Some((entry.transcript_size, entry.transcript_modified_ms))
}

fn stat_transcript(transcript: &Path) -> Option<(u64, i64)> {
    let metadata = fs::metadata(transcript).ok()?;
    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .and_then(|since_epoch| i64::try_from(since_epoch.as_millis()).ok())
        .unwrap_or(0);
    Some((metadata.len(), modified_ms))
}

fn refresh_entries(
    index: &mut IndexFile,
    transcripts: &HashMap<String, PathBuf>,
    stale: &[String],
    progress: &IndexProgress,
) {
    progress.total.store(stale.len(), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    for id in stale {
        refresh_entry(index, id, &transcripts[id]);
        progress.done.fetch_add(1, Ordering::Relaxed);
    }
}

fn refresh_entry(index: &mut IndexFile, id: &str, transcript: &Path) {
    let (Some(tail), Some((size, modified_ms))) = (
        read_transcript_tail(transcript),
        stat_transcript(transcript),
    ) else {
        index.entries.remove(id);
        return;
    };
    let Some(entry) = index.entries.get_mut(id) else {
        return;
    };
    entry.tail_title = tail.title;
    entry.branch = tail.branch;
    entry.model = tail.model;
    entry.transcript_size = size;
    entry.transcript_modified_ms = modified_ms;
}

fn build_chats(index: IndexFile, transcripts: &HashMap<String, PathBuf>) -> Vec<Chat> {
    let mut chats: Vec<Chat> = index
        .entries
        .into_iter()
        .filter_map(|(id, entry)| build_chat(id, entry, transcripts))
        .collect();
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.ts_ms));
    chats
}

fn build_chat(
    id: String,
    entry: IndexEntry,
    transcripts: &HashMap<String, PathBuf>,
) -> Option<Chat> {
    let transcript = transcripts.get(&id)?.clone();
    let mut prompts = entry.prompts_in_file_order;
    prompts.reverse();
    let title = pick_title(entry.tail_title, &prompts);
    let prompts_lower = prompts
        .iter()
        .map(|prompt| text::fold_case(prompt))
        .collect();
    Some(Chat {
        id,
        leaf: find_leaf(&entry.dir),
        dir: entry.dir,
        ts_ms: entry.ts_ms,
        title,
        branch: entry.branch,
        model: entry.model,
        size: entry.transcript_size,
        count: entry.count,
        prompts,
        prompts_lower,
        transcript,
    })
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod index_tests;
