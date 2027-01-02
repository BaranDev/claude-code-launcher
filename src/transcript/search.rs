use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::reader::{Joiner, Message, Role, ToolUse, for_each_line, parse_part};
use crate::chats::Chat;
use crate::text::fold_case;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub chat_index: usize,
    pub role: Role,
    pub at_ms: Option<i64>,
    pub snippet: String,
    pub is_changed_file: bool,
}

struct Hit {
    found: Found,
    uuid: Option<String>,
}

struct Query {
    words: Vec<String>,
    needle: String,
}

struct FileScan<'a> {
    query: &'a Query,
    chat_index: usize,
    limit: usize,
    group_id: Vec<u8>,
    group: Vec<u8>,
    is_group_wanted: bool,
    hits: VecDeque<Hit>,
}

pub fn search_chats(
    chats: &[Chat],
    words: &[String],
    limit_per_chat: usize,
    is_stopped: &AtomicBool,
) -> Vec<Found> {
    let Some(query) = build_query(words) else {
        return Vec::new();
    };
    let jobs: Vec<(usize, &Path)> = chats
        .iter()
        .enumerate()
        .flat_map(|(index, chat)| {
            std::iter::once(&chat.transcript)
                .chain(&chat.previous_transcripts)
                .map(move |path| (index, path.as_path()))
        })
        .collect();
    let next_job = AtomicUsize::new(0);
    let hits = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(1, |count| count.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((chat_index, path)) =
                    jobs.get(next_job.fetch_add(1, Ordering::Relaxed))
                {
                    let found = scan_file(path, &query, *chat_index, limit_per_chat, is_stopped);
                    if let Ok(mut all) = hits.lock() {
                        all.extend(found);
                    }
                }
            });
        }
    });
    let all = hits
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    pick_newest(chats, all, limit_per_chat)
}

fn build_query(words: &[String]) -> Option<Query> {
    let words: Vec<String> = words
        .iter()
        .map(|word| fold_case(word.trim()))
        .filter(|word| !word.is_empty())
        .collect();
    let longest_plain = words
        .iter()
        .filter(|word| word.is_ascii())
        .max_by_key(|word| word.len());
    let chosen = longest_plain.or_else(|| words.first())?;
    let quoted = serde_json::to_string(chosen).ok()?;
    let needle = quoted[1..quoted.len() - 1].to_string();
    Some(Query { words, needle })
}

fn pick_newest(chats: &[Chat], mut hits: Vec<Hit>, limit_per_chat: usize) -> Vec<Found> {
    hits.sort_by(|left, right| {
        let left_chat = left.found.chat_index;
        let right_chat = right.found.chat_index;
        chats[right_chat]
            .ts_ms
            .cmp(&chats[left_chat].ts_ms)
            .then(left_chat.cmp(&right_chat))
            .then(right.found.at_ms.cmp(&left.found.at_ms))
    });
    let mut seen = HashSet::new();
    let mut counts = vec![0; chats.len()];
    let mut kept = Vec::new();
    for Hit { found, uuid } in hits {
        let chat_index = found.chat_index;
        let identity = match found.is_changed_file {
            true => Some(found.snippet.clone()),
            false => uuid,
        };
        let is_repeat =
            identity.is_some_and(|key| !seen.insert((chat_index, found.is_changed_file, key)));
        if is_repeat || counts[chat_index] >= limit_per_chat {
            continue;
        }
        counts[chat_index] += 1;
        kept.push(found);
    }
    kept
}

fn scan_file(
    path: &Path,
    query: &Query,
    chat_index: usize,
    limit: usize,
    is_stopped: &AtomicBool,
) -> VecDeque<Hit> {
    let mut scan = FileScan {
        query,
        chat_index,
        limit,
        group_id: Vec::new(),
        group: Vec::new(),
        is_group_wanted: false,
        hits: VecDeque::new(),
    };
    let read = for_each_line(path, &mut |line| {
        scan.take_line(line);
        !is_stopped.load(Ordering::Relaxed)
    });
    if read.is_ok() {
        scan.finish_group();
    }
    scan.hits
}

impl FileScan<'_> {
    fn take_line(&mut self, line: &[u8]) {
        let has_needle = contains_ignoring_case(line, &self.query.needle);
        let Some(id) = find_reply_id(line) else {
            self.take_single_line(line, has_needle);
            return;
        };
        if id != self.group_id.as_slice() {
            self.finish_group();
            self.group_id.extend_from_slice(id);
        }
        self.group.extend_from_slice(line);
        self.is_group_wanted |= has_needle;
    }

    fn take_single_line(&mut self, line: &[u8], has_needle: bool) {
        if !has_needle || contains_bytes(line, "\"type\":\"tool_result\"") {
            return;
        }
        let mut joiner = Joiner::default();
        let finished = parse_part(line).and_then(|part| joiner.add_part(part));
        for message in finished.into_iter().chain(joiner.take_message()) {
            self.check_message(message);
        }
    }

    fn finish_group(&mut self) {
        let group = std::mem::take(&mut self.group);
        self.group_id.clear();
        if !std::mem::take(&mut self.is_group_wanted) {
            return;
        }
        let mut joiner = Joiner::default();
        for line in group.split_inclusive(|byte| *byte == b'\n') {
            let finished = parse_part(line).and_then(|part| joiner.add_part(part));
            if let Some(message) = finished {
                self.check_message(message);
            }
        }
        if let Some(message) = joiner.take_message() {
            self.check_message(message);
        }
    }

    fn check_message(&mut self, message: Message) {
        if has_all_words(&message.text, &self.query.words) {
            let snippet = cut_snippet(&message.text, &self.query.words);
            self.keep_hit(&message, snippet, false);
        }
        for path in list_changed_files(&message.tools) {
            if has_all_words(path, &self.query.words) {
                self.keep_hit(&message, format!("Changed {path}"), true);
            }
        }
    }

    fn keep_hit(&mut self, message: &Message, snippet: String, is_changed_file: bool) {
        self.hits.push_back(Hit {
            found: Found {
                chat_index: self.chat_index,
                role: message.role,
                at_ms: message.at_ms,
                snippet,
                is_changed_file,
            },
            uuid: message.uuid.clone(),
        });
        if self.hits.len() > self.limit {
            self.hits.pop_front();
        }
    }
}

fn list_changed_files(tools: &[ToolUse]) -> impl Iterator<Item = &str> {
    tools
        .iter()
        .filter(|tool| ["Edit", "MultiEdit", "Write", "NotebookEdit"].contains(&tool.name.as_str()))
        .filter_map(|tool| tool.target.as_deref())
}

fn find_reply_id(line: &[u8]) -> Option<&[u8]> {
    let key = b"\"id\":\"msg_";
    let mut from = 0;
    while let Some(offset) = line[from..].iter().position(|byte| *byte == b'"') {
        let start = from + offset;
        if line[start..].starts_with(key) {
            let body = &line[start + key.len()..];
            let length = body.iter().position(|byte| *byte == b'"')?;
            return Some(&body[..length]);
        }
        from = start + 1;
    }
    None
}

fn contains_bytes(line: &[u8], part: &str) -> bool {
    std::str::from_utf8(line).is_ok_and(|text| text.contains(part))
}

fn contains_ignoring_case(line: &[u8], needle: &str) -> bool {
    let has_other_i = || {
        line.windows(2)
            .any(|pair| matches!(pair, [0xc4, 0xb0 | 0xb1] | [0xcc, 0x87]))
    };
    if !needle.is_ascii() || (needle.contains('i') && has_other_i()) {
        return fold_case(&String::from_utf8_lossy(line)).contains(needle);
    }
    let needle = needle.as_bytes();
    let Some(last_start) = line.len().checked_sub(needle.len()) else {
        return false;
    };
    let first = needle[0];
    let first_upper = first.to_ascii_uppercase();
    let is_first = |byte: u8| (byte == first) | (byte == first_upper);
    line[..=last_start]
        .chunks(64)
        .enumerate()
        .filter(|(_, chunk)| {
            chunk
                .iter()
                .fold(false, |found, byte| found | is_first(*byte))
        })
        .any(|(number, chunk)| {
            (number * 64..number * 64 + chunk.len()).any(|start| {
                is_first(line[start])
                    && line[start..start + needle.len()].eq_ignore_ascii_case(needle)
            })
        })
}

fn has_all_words(text: &str, words: &[String]) -> bool {
    let lower = fold_case(text);
    words.iter().all(|word| lower.contains(word.as_str()))
}

fn lower_letter(letter: char) -> char {
    match letter {
        '\u{131}' => 'i',
        _ => letter.to_lowercase().next().unwrap_or(letter),
    }
}

fn cut_snippet(text: &str, words: &[String]) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters: Vec<char> = flat.chars().collect();
    let lower: String = letters.iter().copied().map(lower_letter).collect();
    let at = words
        .first()
        .and_then(|word| lower.find(word.as_str()))
        .map_or(0, |byte| lower[..byte].chars().count());
    let start = at.saturating_sub(40);
    let end = letters.len().min(start + 160);
    let mut snippet: String = letters[start..end].iter().collect();
    if start > 0 {
        snippet.insert_str(0, "...");
    }
    if end < letters.len() {
        snippet.push_str("...");
    }
    snippet
}

pub fn build_search_json(chats: &[Chat], found: &[Found]) -> String {
    let rows: Vec<Value> = found
        .iter()
        .filter_map(|item| {
            let chat = chats.get(item.chat_index)?;
            let role = match item.role {
                Role::You => "you",
                Role::Claude => "claude",
            };
            let at = item
                .at_ms
                .and_then(|at_ms| jiff::Timestamp::from_millisecond(at_ms).ok())
                .map(|time| time.to_string());
            Some(json!({
                "chat_id": chat.id,
                "title": chat.title,
                "folder": chat.dir,
                "role": role,
                "at": at,
                "snippet": item.snippet,
            }))
        })
        .collect();
    Value::Array(rows).to_string()
}
