use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::text;

pub fn clean_title(raw: &str) -> Option<String> {
    let spaced: String = raw
        .chars()
        .map(|glyph| match glyph.is_control() || glyph.is_whitespace() {
            true => ' ',
            false => glyph,
        })
        .filter(|glyph| !text::is_format_char(*glyph))
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let capped: String = joined.chars().take(200).collect();
    let title = capped.trim();
    (!title.is_empty()).then(|| title.to_string())
}

pub fn rename_chat(transcript: &Path, session_id: &str, title: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .open(transcript)?;
    let separator = match ends_with_newline(&mut file)? {
        true => "",
        false => "\n",
    };
    let title = serde_json::to_string(title)?;
    let session_id = serde_json::to_string(session_id)?;
    let lines = format!(
        "{separator}{{\"type\":\"custom-title\",\"customTitle\":{title},\"sessionId\":{session_id}}}\n{{\"type\":\"agent-name\",\"agentName\":{title},\"sessionId\":{session_id}}}\n"
    );
    file.write_all(lines.as_bytes())
}

fn ends_with_newline(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0u8; 1];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::load_chats;
    use std::fs;
    use tempfile::TempDir;

    const ID: &str = "1bcd261a-8774-434e-acaa-1c2c778bb87b";

    fn transcript_in(dir: &TempDir, body: &str) -> std::path::PathBuf {
        let path = dir.path().join(format!("{ID}.jsonl"));
        fs::write(&path, body).unwrap();
        path
    }

    fn appended_lines(path: &Path, original: &str) -> Vec<serde_json::Value> {
        let written = fs::read_to_string(path).unwrap();
        written[original.len()..]
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn appends_both_lines_in_claude_code_format() {
        let dir = TempDir::new().unwrap();
        let original = "{\"type\":\"user\"}\n";
        let path = transcript_in(&dir, original);
        rename_chat(&path, ID, "Private Image Studio Chat").unwrap();
        let lines = appended_lines(&path, original);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["type"], "custom-title");
        assert_eq!(lines[0]["customTitle"], "Private Image Studio Chat");
        assert_eq!(lines[0]["sessionId"], ID);
        assert_eq!(lines[1]["type"], "agent-name");
        assert_eq!(lines[1]["agentName"], "Private Image Studio Chat");
        assert_eq!(lines[1]["sessionId"], ID);
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.ends_with(&format!(
            "{{\"type\":\"agent-name\",\"agentName\":\"Private Image Studio Chat\",\"sessionId\":\"{ID}\"}}\n"
        )));
        assert!(written[original.len()..].starts_with(&format!(
            "{{\"type\":\"custom-title\",\"customTitle\":\"Private Image Studio Chat\",\"sessionId\":\"{ID}\"}}\n"
        )));
    }

    #[test]
    fn adds_newline_when_file_lacks_one() {
        let dir = TempDir::new().unwrap();
        let original = "{\"type\":\"user\"}";
        let path = transcript_in(&dir, original);
        rename_chat(&path, ID, "Next").unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("{\"type\":\"user\"}\n{\"type\":\"custom-title\""));
        assert_eq!(written.lines().count(), 3);
    }

    #[test]
    fn empty_file_gets_no_leading_newline() {
        let dir = TempDir::new().unwrap();
        let path = transcript_in(&dir, "");
        rename_chat(&path, ID, "Next").unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("{\"type\":\"custom-title\"")
        );
    }

    #[test]
    fn escapes_quotes_backslashes_and_unicode() {
        let dir = TempDir::new().unwrap();
        let path = transcript_in(&dir, "{}\n");
        let title = "Demo \"Chat\" \\ Türkçe 🦀";
        rename_chat(&path, ID, title).unwrap();
        let lines = appended_lines(&path, "{}\n");
        assert_eq!(lines[0]["customTitle"], title);
        assert_eq!(lines[1]["agentName"], title);
    }

    #[test]
    fn missing_transcript_is_an_error_and_creates_nothing() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("gone.jsonl");
        assert!(rename_chat(&path, ID, "Next").is_err());
        assert!(!path.exists());
    }

    #[test]
    fn loader_reads_the_new_title() {
        let claude = TempDir::new().unwrap();
        let history = format!(
            "{{\"display\":\"first prompt\",\"timestamp\":1,\"project\":\"D:\\\\a\",\"sessionId\":\"{ID}\"}}\n"
        );
        fs::write(claude.path().join("history.jsonl"), history).unwrap();
        let project = claude.path().join("projects").join("demo");
        fs::create_dir_all(&project).unwrap();
        let path = project.join(format!("{ID}.jsonl"));
        fs::write(&path, "{\"type\":\"user\"}\n").unwrap();
        assert_eq!(load_chats(claude.path(), 10)[0].title, "first prompt");
        rename_chat(&path, ID, "Demo \"Chat\" Türkçe").unwrap();
        let chats = load_chats(claude.path(), 10);
        assert_eq!(chats[0].title, "Demo \"Chat\" Türkçe");
        assert_eq!(chats[0].transcript, path);
    }

    #[test]
    fn clean_title_drops_controls_caps_length_and_rejects_empty() {
        assert_eq!(
            clean_title("  hello\n\tworld\u{7} ").as_deref(),
            Some("hello world")
        );
        assert_eq!(
            clean_title("a\u{2028}b\u{2029}c\u{202e}d\u{200b}e").as_deref(),
            Some("a b cde")
        );
        assert_eq!(clean_title("   \n\t "), None);
        assert_eq!(clean_title(""), None);
        let long = "ab".repeat(150);
        assert_eq!(clean_title(&long).unwrap().chars().count(), 200);
        let emoji = "🦀".repeat(250);
        assert_eq!(clean_title(&emoji).unwrap().chars().count(), 200);
    }
}
