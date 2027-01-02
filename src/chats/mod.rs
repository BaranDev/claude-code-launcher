use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::color::Rgb;
use crate::transcript::reader::for_each_message;

pub mod accounts;
pub mod continued;
pub mod index;
pub mod moved;
pub mod ready;
pub mod rename;
pub mod retention;
pub mod running;
pub mod total_size;
pub mod trash;

const UNTITLED: &str = "(untitled)";

#[derive(Clone, Debug, Default)]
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
    pub modified_ms: i64,
    pub days_left: Option<i64>,
    pub previous_ids: Vec<String>,
    pub previous_transcripts: Vec<PathBuf>,
    pub continued_in: Option<String>,
    pub is_in_trash: bool,
    pub is_gone: bool,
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
    continued_in: Option<String>,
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
    let minor = Some(leading_digits(parts.next()?)).filter(|digits| digits.len() <= 2);
    let is_family = !family.is_empty() && family.bytes().all(|byte| byte.is_ascii_lowercase());
    if !is_family || !is_digits(major) || minor.is_some_and(str::is_empty) {
        return None;
    }
    let mut letters = family.chars();
    let first = letters.next()?.to_ascii_uppercase();
    let minor = minor.map_or_else(String::new, |digits| format!(".{digits}"));
    Some(format!("{first}{} {major}{minor}", letters.as_str()))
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
        continued_in: continued::find_continued_id(&text),
    })
}

pub fn is_safe_chat_id(id: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    !id.is_empty() && !id.starts_with('-') && id.bytes().all(is_plain)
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
                .filter(|id| is_safe_chat_id(id))
            else {
                continue;
            };
            transcripts.insert(id.to_string(), path.clone());
        }
    }
    transcripts
}

fn find_transcript(claude_dir: &Path, id: &str) -> Option<PathBuf> {
    fs::read_dir(claude_dir.join("projects"))
        .ok()?
        .flatten()
        .map(|project| project.path().join(format!("{id}.jsonl")))
        .find(|path| path.is_file())
}

pub fn has_empty_transcript(claude_dir: &Path, id: &str) -> bool {
    find_transcript(claude_dir, id).is_some_and(|path| has_no_messages(&path))
}

fn has_no_messages(transcript: &Path) -> bool {
    let mut is_empty = true;
    let read = for_each_message(transcript, &mut |_| {
        is_empty = false;
        false
    });
    read.is_ok() && is_empty
}

impl Chat {
    pub fn find_id_with_messages(&self) -> &str {
        let older = self.previous_ids.iter().zip(&self.previous_transcripts);
        std::iter::once((&self.id, &self.transcript))
            .chain(older)
            .find(|(_, transcript)| !has_no_messages(transcript))
            .map_or(&self.id, |(id, _)| id)
    }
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
        .unwrap_or_else(|| UNTITLED.to_string())
}

#[cfg(test)]
mod tests;
