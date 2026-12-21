use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::color::Rgb;
use crate::text;

pub mod index;
pub mod rename;

#[derive(Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub dir: String,
    pub leaf: String,
    pub ts_ms: i64,
    pub title: String,
    pub branch: Option<String>,
    pub model: Option<String>,
    pub size: u64,
    pub count: usize,
    pub prompts: Vec<String>,
    pub prompts_lower: Vec<String>,
    pub transcript: PathBuf,
}

#[derive(Deserialize)]
struct HistoryLine {
    project: Option<String>,
    timestamp: Option<i64>,
    display: Option<String>,
}

struct TranscriptTail {
    title: Option<String>,
    branch: Option<String>,
    model: Option<String>,
    size: u64,
}

pub fn project_color(leaf: &str, palette: &[Rgb]) -> Rgb {
    let sum: usize = leaf.chars().map(|letter| letter as usize).sum();
    palette[sum % palette.len()]
}

pub fn format_age(now_ms: i64, ts_ms: i64) -> String {
    let seconds = (now_ms - ts_ms) / 1000;
    match seconds {
        ..60 => "now".to_string(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

pub fn format_age_phrase(now_ms: i64, ts_ms: i64) -> String {
    let age = format_age(now_ms, ts_ms);
    if age == "now" {
        return "just now".to_string();
    }
    format!("{age} ago")
}

pub fn format_size(bytes: u64) -> String {
    let mut amount = bytes as f64;
    for unit in ["B", "KB", "MB"] {
        if amount < 1024.0 {
            return format_amount(amount, unit);
        }
        amount /= 1024.0;
    }
    format_amount(amount, "GB")
}

fn format_amount(amount: f64, unit: &str) -> String {
    match unit {
        "MB" | "GB" => format!("{amount:.1} {unit}"),
        _ => format!("{} {unit}", amount as u64),
    }
}

pub fn pretty_model(model: &str) -> String {
    parse_model_family(model).unwrap_or_else(|| model.to_string())
}

fn parse_model_family(model: &str) -> Option<String> {
    let mut parts = model.strip_prefix("claude-")?.split('-');
    let family = parts.next()?;
    let major = parts.next()?;
    let minor = parts.next()?;
    let minor_digits = leading_digits(minor);
    let is_family = !family.is_empty() && family.bytes().all(|byte| byte.is_ascii_lowercase());
    if !is_family || !is_digits(major) || minor_digits.is_empty() {
        return None;
    }
    let mut letters = family.chars();
    let first = letters.next()?.to_ascii_uppercase();
    Some(format!(
        "{first}{} {major}.{minor_digits}",
        letters.as_str()
    ))
}

fn leading_digits(text: &str) -> &str {
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    &text[..length]
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn find_last_escaped(text: &str, key: &str) -> Option<String> {
    let mut end = text.len();
    while let Some(start) = text[..end].rfind(key) {
        let body = &text[start + key.len()..];
        if let Some(length) = escaped_length(body) {
            return Some(body[..length].to_string());
        }
        end = start;
    }
    None
}

fn escaped_length(body: &str) -> Option<usize> {
    let mut skip_next = false;
    for (index, byte) in body.bytes().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        match byte {
            b'\\' => skip_next = true,
            b'"' => return Some(index),
            _ => {}
        }
    }
    None
}

fn find_last_plain(text: &str, key: &str, min_length: usize) -> Option<String> {
    let mut end = text.len();
    while let Some(start) = text[..end].rfind(key) {
        let body = &text[start + key.len()..];
        if let Some(length) = body.find('"').filter(|length| *length >= min_length) {
            return Some(body[..length].to_string());
        }
        end = start;
    }
    None
}

pub fn read_custom_title(path: &Path) -> Option<String> {
    read_transcript_tail(path)?.title
}

fn read_transcript_tail(path: &Path) -> Option<TranscriptTail> {
    let mut file = fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(262_144)))
        .ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let title = find_last_escaped(&text, "\"customTitle\":\"")
        .and_then(|raw| serde_json::from_str::<String>(&format!("\"{raw}\"")).ok());
    let branch = find_last_plain(&text, "\"gitBranch\":\"", 0);
    let model = find_last_plain(&text, "\"model\":\"claude-", 1)
        .map(|rest| pretty_model(&format!("claude-{rest}")));
    Some(TranscriptTail {
        title,
        branch,
        model,
        size,
    })
}

fn find_transcripts(claude_dir: &Path) -> HashMap<String, PathBuf> {
    let mut transcripts = HashMap::new();
    let Ok(projects) = fs::read_dir(claude_dir.join("projects")) else {
        return transcripts;
    };
    for project in projects.flatten() {
        let Ok(files) = fs::read_dir(project.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            let Some(id) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".jsonl"))
            else {
                continue;
            };
            transcripts.insert(id.to_string(), path.clone());
        }
    }
    transcripts
}

fn extract_session_id(line: &str) -> Option<&str> {
    let key = "\"sessionId\":\"";
    let body = &line[line.find(key)? + key.len()..];
    let length = body
        .bytes()
        .take_while(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte) || *byte == b'-')
        .count();
    let id = &body[..length];
    (body.as_bytes().get(length) == Some(&b'"') && !id.is_empty()).then_some(id)
}

pub fn find_leaf(dir: &str) -> String {
    let trimmed = dir.trim_end_matches(['\\', '/']);
    let leaf = trimmed.rsplit(['\\', '/']).next().unwrap_or("");
    if leaf.is_empty() {
        return dir.to_string();
    }
    leaf.to_string()
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_typed_prompt(prompt: &str) -> bool {
    !["/", "[Pasted", "[Image"]
        .iter()
        .any(|prefix| prompt.starts_with(prefix))
}

fn pick_title(tail_title: Option<String>, prompts: &[String]) -> String {
    if let Some(title) = tail_title.filter(|title| !title.is_empty()) {
        return title;
    }
    prompts
        .iter()
        .find(|prompt| is_typed_prompt(prompt))
        .cloned()
        .unwrap_or_else(|| "(untitled)".to_string())
}

struct Draft {
    id: String,
    path: PathBuf,
    dir: String,
    ts_ms: i64,
    count: usize,
    prompts: Vec<String>,
}

fn start_draft(id: &str, path: &Path, entry: &HistoryLine) -> Draft {
    Draft {
        id: id.to_string(),
        path: path.to_path_buf(),
        dir: entry.project.clone().unwrap_or_default(),
        ts_ms: entry.timestamp.unwrap_or(0),
        count: 0,
        prompts: Vec::new(),
    }
}

fn finish_draft(draft: Draft) -> Option<Chat> {
    let tail = read_transcript_tail(&draft.path)?;
    let title = pick_title(tail.title, &draft.prompts);
    let prompts_lower = draft
        .prompts
        .iter()
        .map(|prompt| text::fold_case(prompt))
        .collect();
    Some(Chat {
        leaf: find_leaf(&draft.dir),
        id: draft.id,
        dir: draft.dir,
        ts_ms: draft.ts_ms,
        title,
        branch: tail.branch,
        model: tail.model,
        size: tail.size,
        count: draft.count,
        prompts: draft.prompts,
        prompts_lower,
        transcript: draft.path,
    })
}

const HISTORY_BLOCK_BYTES: usize = 64 * 1024;

struct Collector {
    limit: usize,
    transcripts: HashMap<String, PathBuf>,
    drafts: Vec<Draft>,
    positions: HashMap<String, usize>,
}

impl Collector {
    fn take_line(&mut self, line: &str) {
        let Some(id) = extract_session_id(line) else {
            return;
        };
        let known = self.positions.get(id).copied();
        let admissible = known.is_some()
            || (self.drafts.len() < self.limit && self.transcripts.contains_key(id));
        if !admissible {
            return;
        }
        let Ok(entry) = serde_json::from_str::<HistoryLine>(line) else {
            return;
        };
        let position = match known {
            Some(position) => position,
            None => self.start_session(id, &entry),
        };
        let draft = &mut self.drafts[position];
        draft.count += 1;
        let prompt = collapse_whitespace(entry.display.as_deref().unwrap_or(""));
        if !prompt.is_empty() {
            draft.prompts.push(prompt);
        }
    }

    fn start_session(&mut self, id: &str, entry: &HistoryLine) -> usize {
        self.drafts
            .push(start_draft(id, &self.transcripts[id], entry));
        self.positions.insert(id.to_string(), self.drafts.len() - 1);
        self.drafts.len() - 1
    }
}

fn join_pending(tail: &[u8], pending: &[Vec<u8>]) -> Vec<u8> {
    let mut line = tail.to_vec();
    for piece in pending.iter().rev() {
        line.extend_from_slice(piece);
    }
    line
}

fn pass_lines_backwards(
    file: &mut fs::File,
    block_bytes: usize,
    mut take: impl FnMut(&str),
) -> std::io::Result<()> {
    let mut position = file.metadata()?.len();
    let mut pending: Vec<Vec<u8>> = Vec::new();
    let mut is_file_end = true;
    while position > 0 {
        let step = (block_bytes as u64).min(position);
        position -= step;
        file.seek(SeekFrom::Start(position))?;
        let mut buffer = vec![0u8; step as usize];
        file.read_exact(&mut buffer)?;
        let Some(first_newline) = buffer.iter().position(|byte| *byte == b'\n') else {
            pending.push(buffer);
            continue;
        };
        let head = buffer[..first_newline].to_vec();
        let mut segments: Vec<&[u8]> = buffer[first_newline + 1..]
            .split(|byte| *byte == b'\n')
            .collect();
        let tail = segments.pop().unwrap_or_default();
        let joined = join_pending(tail, &pending);
        take_segment(&joined, is_file_end, &mut take);
        is_file_end = false;
        for segment in segments.iter().rev() {
            take_segment(segment, false, &mut take);
        }
        pending = vec![head];
    }
    let joined = join_pending(&[], &pending);
    take_segment(&joined, is_file_end, &mut take);
    Ok(())
}

fn take_segment(segment: &[u8], is_file_end: bool, take: &mut impl FnMut(&str)) {
    let trimmed = match segment.strip_suffix(b"\r") {
        Some(rest) if !is_file_end => rest,
        _ => segment,
    };
    take(&String::from_utf8_lossy(trimmed));
}

pub fn load_chats(claude_dir: &Path, limit: usize) -> Vec<Chat> {
    load_chats_in_blocks(claude_dir, limit, HISTORY_BLOCK_BYTES)
}

fn load_chats_in_blocks(claude_dir: &Path, limit: usize, block_bytes: usize) -> Vec<Chat> {
    let Ok(mut file) = fs::File::open(claude_dir.join("history.jsonl")) else {
        return Vec::new();
    };
    let mut collector = Collector {
        limit,
        transcripts: find_transcripts(claude_dir),
        drafts: Vec::new(),
        positions: HashMap::new(),
    };
    let _ = pass_lines_backwards(&mut file, block_bytes, |line| collector.take_line(line));
    collector
        .drafts
        .into_iter()
        .filter_map(finish_draft)
        .collect()
}

#[cfg(test)]
mod tests;
