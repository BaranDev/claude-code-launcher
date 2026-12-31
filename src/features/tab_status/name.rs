use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use serde::Deserialize;

use crate::chats::{find_leaf, read_custom_title};
use crate::text::{take_cells, width};
use crate::transcript::reader::remove_command_noise;

const NAME_CELLS: usize = 40;

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: Option<String>,
    message: Option<Message>,
    #[serde(rename = "isMeta", default)]
    is_hidden: bool,
}

#[derive(Deserialize)]
struct Message {
    content: Option<serde_json::Value>,
}

fn cut_to_cells(text: &str) -> String {
    if width(text) <= NAME_CELLS {
        return text.to_string();
    }
    let head = take_cells(text, NAME_CELLS - 1);
    let cuts_inside_word = text[head.len()..]
        .chars()
        .next()
        .is_some_and(|next| !next.is_whitespace());
    let end = head
        .rfind(' ')
        .filter(|_| cuts_inside_word)
        .unwrap_or(head.len());
    format!("{}…", head[..end].trim_end())
}

fn find_command_words(text: &str) -> Option<&str> {
    let (_, rest) = text.split_once("<command-args>")?;
    let (words, _) = rest.split_once("</command-args>")?;
    Some(words)
}

fn drop_paste_mark(text: &str) -> &str {
    let after_mark = text
        .strip_prefix("<pasted_content")
        .and_then(|rest| rest.split_once('>'));
    after_mark.map_or(text, |(_, pasted)| pasted)
}

fn name_from_prompt(prompt: &str) -> Option<String> {
    let typed = remove_command_noise(prompt);
    shorten_name(drop_paste_mark(&typed))
        .or_else(|| find_command_words(prompt).and_then(shorten_name))
}

pub fn shorten_name(text: &str) -> Option<String> {
    let line = text.lines().find(|line| !line.trim().is_empty())?;
    let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(cut_to_cells(&collapsed))
}

fn find_string_prompt(line: &[u8]) -> Option<String> {
    let entry: Entry = serde_json::from_slice(line).ok()?;
    if entry.is_hidden || entry.kind.as_deref() != Some("user") {
        return None;
    }
    match entry.message?.content? {
        serde_json::Value::String(prompt) => Some(prompt),
        _ => None,
    }
}

fn read_first_user_prompt(path: &Path) -> Option<String> {
    let mut reader = BufReader::new(File::open(path).ok()?.take(1024 * 1024));
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            return None;
        }
        if let Some(prompt) = find_string_prompt(&line).and_then(|text| name_from_prompt(&text)) {
            return Some(prompt);
        }
    }
}

pub fn find_chat_name(
    transcript: Option<&Path>,
    prompt: Option<&str>,
    cwd: Option<&str>,
) -> String {
    transcript
        .and_then(read_custom_title)
        .and_then(|title| shorten_name(&title))
        .or_else(|| transcript.and_then(read_first_user_prompt))
        .or_else(|| prompt.and_then(name_from_prompt))
        .or_else(|| cwd.and_then(|dir| shorten_name(&find_leaf(dir))))
        .unwrap_or_else(|| "Claude Code".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::width;
    use std::fs;

    fn transcript_with(lines: &[serde_json::Value]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chat.jsonl");
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        fs::write(&path, text).unwrap();
        (dir, path)
    }

    fn user(content: serde_json::Value) -> serde_json::Value {
        serde_json::json!({"type": "user", "message": {"role": "user", "content": content}})
    }

    #[test]
    fn custom_title_wins() {
        let (_dir, path) = transcript_with(&[
            user(serde_json::json!("first prompt")),
            serde_json::json!({"type": "custom-title", "customTitle": "Renamed chat"}),
        ]);
        let name = find_chat_name(Some(&path), Some("stdin prompt"), Some("/x/y"));
        assert_eq!(name, "Renamed chat");
    }

    #[test]
    fn first_string_user_prompt_from_head() {
        let (_dir, path) = transcript_with(&[
            serde_json::json!({"type": "summary", "summary": "s"}),
            user(serde_json::json!([{"type": "tool_result", "content": "out"}])),
            user(serde_json::json!("  fix the\n  login   bug\nsecond line")),
            user(serde_json::json!("later prompt")),
        ]);
        let name = find_chat_name(Some(&path), Some("stdin prompt"), Some("/x/y"));
        assert_eq!(name, "fix the");
    }

    #[test]
    fn what_claude_adds_by_itself_never_becomes_the_name() {
        let hidden = "<local-command-caveat>The command below was run</local-command-caveat>";
        let mut caveat = user(serde_json::json!(hidden));
        caveat["isMeta"] = serde_json::json!(true);
        let command = "<command-name>/effort</command-name>\n<command-message>effort</command-message>\n<command-args></command-args>";
        let start = [
            caveat,
            user(serde_json::json!(hidden)),
            user(serde_json::json!(command)),
            user(serde_json::json!(
                "<local-command-stdout>Set</local-command-stdout>"
            )),
        ];
        let (_dir, path) = transcript_with(&start);
        assert_eq!(find_chat_name(Some(&path), None, Some("/x/shop")), "shop");
        let name_with = |prompt: &str| {
            let mut lines = start.to_vec();
            lines.push(user(serde_json::json!(prompt)));
            let (_dir, path) = transcript_with(&lines);
            find_chat_name(Some(&path), None, Some("/x/shop"))
        };
        assert_eq!(name_with("fix the login"), "fix the login");
        assert_eq!(
            name_with("<command-name>/audit</command-name><command-args>the shop</command-args>"),
            "the shop"
        );
        assert_eq!(
            name_with("<pasted_content id=\"a1\">\nerror 42\n</pasted_content>"),
            "error 42"
        );
        assert_eq!(name_with("compare <a> and <b>"), "compare <a> and <b>");
    }

    #[test]
    fn prompt_then_folder_fallback() {
        let missing = Path::new("/definitely/not/here.jsonl");
        assert_eq!(
            find_chat_name(Some(missing), Some("  stdin   prompt "), Some("/x/y")),
            "stdin prompt"
        );
        assert_eq!(
            find_chat_name(None, Some("  \n "), Some("D:\\a\\b c\\")),
            "b c"
        );
        assert_eq!(find_chat_name(None, None, Some("/x/y")), "y");
        assert_eq!(find_chat_name(None, None, None), "Claude Code");
    }

    #[test]
    fn cuts_at_word_to_40_cells_with_wide_chars() {
        let long = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
        let name = find_chat_name(None, Some(long), None);
        assert_eq!(name, "alpha beta gamma delta epsilon zeta eta…");
        assert!(width(&name) <= 40);
        let exact = "x".repeat(40);
        assert_eq!(find_chat_name(None, Some(&exact), None), exact);
        let wide = "日本語のテキスト".repeat(5);
        let cut = find_chat_name(None, Some(&wide), None);
        assert!(cut.ends_with('…'));
        assert!(width(&cut) <= 40, "{cut} {}", width(&cut));
        assert!(width(&cut) >= 38);
    }

    #[test]
    fn head_read_stops_at_one_megabyte() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.jsonl");
        let filler = format!(
            "{}\n",
            serde_json::json!({"type": "x", "pad": "p".repeat(1000)})
        );
        let mut text = filler.repeat(1100);
        text.push_str(&format!("{}\n", user(serde_json::json!("too late"))));
        fs::write(&path, text).unwrap();
        assert_eq!(find_chat_name(Some(&path), None, Some("/x/y")), "y");
    }
}
