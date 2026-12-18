use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::color::Rgb;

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

fn find_leaf(dir: &str) -> String {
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
        .map(|prompt| prompt.to_lowercase())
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
    })
}

pub fn load_chats(claude_dir: &Path, limit: usize) -> Vec<Chat> {
    let Ok(raw) = fs::read(claude_dir.join("history.jsonl")) else {
        return Vec::new();
    };
    let history = String::from_utf8_lossy(&raw);
    let transcripts = find_transcripts(claude_dir);
    let mut drafts: Vec<Draft> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for line in history.lines().rev() {
        let Some(id) = extract_session_id(line) else {
            continue;
        };
        let known = positions.get(id).copied();
        let admissible = known.is_some() || (drafts.len() < limit && transcripts.contains_key(id));
        if !admissible {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<HistoryLine>(line) else {
            continue;
        };
        let position = match known {
            Some(position) => position,
            None => {
                drafts.push(start_draft(id, &transcripts[id], &entry));
                positions.insert(id.to_string(), drafts.len() - 1);
                drafts.len() - 1
            }
        };
        let draft = &mut drafts[position];
        draft.count += 1;
        let prompt = collapse_whitespace(entry.display.as_deref().unwrap_or(""));
        if !prompt.is_empty() {
            draft.prompts.push(prompt);
        }
    }
    drafts.into_iter().filter_map(finish_draft).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    const ID_A: &str = "aaaaaaaa-0000-0000-0000-000000000001";
    const ID_B: &str = "bbbbbbbb-0000-0000-0000-000000000002";
    const ID_C: &str = "cccccccc-0000-0000-0000-000000000003";

    fn history_line(id: &str, project: &str, timestamp: i64, display: &str) -> String {
        let project = serde_json::to_string(project).unwrap();
        let display = serde_json::to_string(display).unwrap();
        format!(
            "{{\"display\":{display},\"timestamp\":{timestamp},\"project\":{project},\"sessionId\":\"{id}\"}}"
        )
    }

    fn write_claude_dir(history: &[String], transcripts: &[(&str, &str)]) -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("history.jsonl"), history.join("\n") + "\n").unwrap();
        let project_dir = dir.path().join("projects").join("demo");
        fs::create_dir_all(&project_dir).unwrap();
        for (id, body) in transcripts {
            fs::write(project_dir.join(format!("{id}.jsonl")), body).unwrap();
        }
        dir
    }

    #[test]
    fn loads_newest_first_with_limit() {
        let history = vec![
            history_line(ID_A, "D:\\a", 1, "one"),
            history_line(ID_B, "D:\\b", 2, "two"),
            history_line(ID_C, "D:\\c", 3, "three"),
        ];
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n"), (ID_B, "{}\n"), (ID_C, "{}\n")]);
        let chats = load_chats(dir.path(), 2);
        let ids: Vec<&str> = chats.iter().map(|chat| chat.id.as_str()).collect();
        assert_eq!(ids, vec![ID_C, ID_B]);
    }

    #[test]
    fn skips_sessions_without_transcript() {
        let history = vec![
            history_line(ID_A, "D:\\a", 1, "one"),
            history_line(ID_B, "D:\\b", 2, "two"),
        ];
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n")]);
        let chats = load_chats(dir.path(), 50);
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].id, ID_A);
    }

    #[test]
    fn keeps_all_prompts_newest_first() {
        let history: Vec<String> = (1..=7)
            .map(|number| history_line(ID_A, "D:\\a", number, &format!("Prompt  {number}")))
            .collect();
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n")]);
        let chat = &load_chats(dir.path(), 50)[0];
        assert_eq!(chat.prompts.len(), 7);
        assert_eq!(chat.count, 7);
        assert_eq!(chat.prompts[0], "Prompt 7");
        assert_eq!(chat.prompts_lower[0], "prompt 7");
        assert_eq!(chat.ts_ms, 7);
    }

    #[test]
    fn reads_title_branch_model_from_transcript_tail() {
        let transcript = concat!(
            "{\"customTitle\":\"Old\",\"gitBranch\":\"dev\",\"model\":\"claude-sonnet-4-6\"}\n",
            "{\"customTitle\":\"Demo \\\"Chat\\\"\",\"gitBranch\":\"main\",\"model\":\"claude-opus-5-5\"}\n"
        );
        let history = vec![history_line(ID_A, "D:\\a", 1, "hello")];
        let dir = write_claude_dir(&history, &[(ID_A, transcript)]);
        let chat = &load_chats(dir.path(), 50)[0];
        assert_eq!(chat.title, "Demo \"Chat\"");
        assert_eq!(chat.branch.as_deref(), Some("main"));
        assert_eq!(chat.model.as_deref(), Some("Opus 5.5"));
        assert_eq!(chat.size, transcript.len() as u64);
    }

    #[test]
    fn falls_back_to_first_typed_prompt_then_untitled() {
        let history = vec![
            history_line(ID_A, "D:\\a", 1, "fix login"),
            history_line(ID_A, "D:\\a", 2, "[Pasted text]"),
            history_line(ID_A, "D:\\a", 3, "[Image #1]"),
            history_line(ID_A, "D:\\a", 4, "/clear"),
            history_line(ID_B, "D:\\b", 5, "/clear"),
        ];
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n"), (ID_B, "{}\n")]);
        let chats = load_chats(dir.path(), 50);
        assert_eq!(chats[0].id, ID_B);
        assert_eq!(chats[0].title, "(untitled)");
        assert_eq!(chats[1].title, "fix login");
    }

    #[test]
    fn skips_malformed_and_truncated_lines() {
        let history = vec![
            "not json at all".to_string(),
            history_line(ID_A, "D:\\a", 1, "valid"),
            "{\"sessionId\":\"zzzz\",\"display\":\"x\"}".to_string(),
        ];
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n")]);
        let mut raw = fs::read_to_string(dir.path().join("history.jsonl")).unwrap();
        raw.push_str("{\"display\":\"cut\",\"timestamp\":9,\"project\":\"D:\\\\a\",\"sessionId\":\"aaaaaaaa-00");
        fs::write(dir.path().join("history.jsonl"), raw).unwrap();
        let chats = load_chats(dir.path(), 50);
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].prompts, vec!["valid"]);
    }

    #[test]
    fn missing_history_gives_empty() {
        assert!(load_chats(Path::new("Z:/nope"), 50).is_empty());
    }

    #[test]
    fn leaf_works_for_windows_and_unix_paths() {
        let history = vec![
            history_line(ID_A, "D:\\git clones\\vee\\", 1, "a"),
            history_line(ID_B, "/home/me/code/", 2, "b"),
            history_line(ID_C, "", 3, "c"),
        ];
        let dir = write_claude_dir(&history, &[(ID_A, "{}\n"), (ID_B, "{}\n"), (ID_C, "{}\n")]);
        let chats = load_chats(dir.path(), 50);
        assert_eq!(chats[0].leaf, "");
        assert_eq!(chats[1].leaf, "code");
        assert_eq!(chats[2].leaf, "vee");
    }

    #[test]
    fn formats() {
        assert_eq!(pretty_model("claude-sonnet-4-6-20250101"), "Sonnet 4.6");
        assert_eq!(pretty_model("claude-sonnet-4-6[1m]"), "Sonnet 4.6");
        assert_eq!(pretty_model("claude-opus-4-1m"), "Opus 4.1");
        assert_eq!(pretty_model("gpt"), "gpt");
        assert_eq!(format_age(100_000, 90_000), "now");
        assert_eq!(format_age(3 * 3_600_000 + 1, 0), "3h");
        assert_eq!(format_age(5 * 60_000, 0), "5m");
        assert_eq!(format_age(40 * 86_400_000, 0), "40d");
        assert_eq!(format_size(900), "900 B");
        assert_eq!(format_size(2048), "2 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_size(1_500_000_000), "1.4 GB");
    }

    #[test]
    fn project_color_matches_python() {
        let palette = [
            Rgb(54, 249, 246),
            Rgb(255, 42, 109),
            Rgb(185, 103, 255),
            Rgb(114, 241, 184),
            Rgb(254, 222, 93),
            Rgb(255, 139, 57),
            Rgb(46, 226, 250),
        ];
        assert_eq!(project_color("vee", &palette), Rgb(255, 139, 57));
    }

    #[test]
    #[ignore]
    fn loads_real_history_fast() {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        else {
            return;
        };
        let claude_dir = Path::new(&home).join(".claude");
        if !claude_dir.join("history.jsonl").exists() {
            return;
        }
        let started = std::time::Instant::now();
        let chats = load_chats(&claude_dir, 50);
        let elapsed = started.elapsed();
        println!("loaded {} chats in {elapsed:?}", chats.len());
        assert!(elapsed.as_millis() < 60);
    }
}
