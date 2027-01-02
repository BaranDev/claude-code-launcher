use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

use super::cost::{Usage, count_usage, describe_usage};
use super::export::{build_markdown, write_markdown};
use super::reader::{Role, ToolUse, for_each_message, read_chat, read_messages};
use super::search::{Found, build_search_json, search_chats};
use crate::chats::Chat;

fn user_line(uuid: &str, content: Value) -> Value {
    json!({"type": "user", "uuid": uuid, "timestamp": "2026-01-02T03:04:05.000Z",
        "message": {"role": "user", "content": content}})
}

fn claude_line(uuid: &str, id: &str, block: Value) -> Value {
    json!({"type": "assistant", "uuid": uuid, "timestamp": "2026-01-02T03:04:06.000Z",
        "message": {"id": id, "role": "assistant", "content": [block]}})
}

fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

fn tool_block(name: &str, input: Value) -> Value {
    json!({"type": "tool_use", "id": "toolu_1", "name": name, "input": input})
}

fn flagged(mut line: Value, flag: &str) -> Value {
    line[flag] = json!(true);
    line
}

fn write_lines(dir: &Path, name: &str, lines: &[Value]) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let body: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(&path, body).unwrap();
    path
}

fn sample_chat(dir: &Path) -> PathBuf {
    let result = json!([{"type": "tool_result", "tool_use_id": "toolu_1", "content": "secret"}]);
    let noise = "<command-name>/clear</command-name><local-command-stdout>x</local-command-stdout>";
    write_lines(
        dir,
        "a.jsonl",
        &[
            user_line(
                "u1",
                json!("fix the Login<system-reminder>hidden</system-reminder>"),
            ),
            claude_line("a1", "msg_1", json!({"type": "thinking", "thinking": "hm"})),
            claude_line("a2", "msg_1", text_block("Looking now")),
            claude_line(
                "a3",
                "msg_1",
                tool_block("Edit", json!({"file_path": "D:\\work\\src\\auth.rs"})),
            ),
            user_line("r1", result),
            claude_line(
                "a4",
                "msg_1",
                tool_block("Bash", json!({"command": "cargo test\nsecond"})),
            ),
            flagged(user_line("m1", json!("meta")), "isMeta"),
            flagged(user_line("s1", json!("side")), "isSidechain"),
            flagged(user_line("c1", json!("summary")), "isCompactSummary"),
            user_line("u2", json!(noise)),
            json!({"type": "custom-title", "customTitle": "t"}),
            claude_line("a5", "msg_2", text_block("The button is Done")),
        ],
    )
}

fn chat(id: &str, ts_ms: i64, transcript: PathBuf) -> Chat {
    Chat {
        id: id.to_string(),
        title: format!("title {id}"),
        dir: "D:\\work".to_string(),
        ts_ms,
        transcript,
        ..Chat::default()
    }
}

fn search(chats: &[Chat], words: &[&str], limit: usize) -> Vec<Found> {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    search_chats(chats, &words, limit, &AtomicBool::new(false))
}

#[test]
fn reads_only_what_was_said() {
    let dir = tempdir().unwrap();
    let messages = read_messages(&sample_chat(dir.path())).unwrap();
    let texts: Vec<&str> = messages
        .iter()
        .map(|message| message.text.as_str())
        .collect();
    assert_eq!(
        texts,
        vec!["fix the Login", "Looking now", "The button is Done"]
    );
    assert_eq!(messages[0].role, Role::You);
    assert_eq!(messages[0].at_ms, Some(1_767_323_045_000));
    assert_eq!(messages[1].uuid.as_deref(), Some("a1"));
    let targets: Vec<Option<&str>> = messages[1]
        .tools
        .iter()
        .map(|tool: &ToolUse| tool.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        vec![Some("D:\\work\\src\\auth.rs"), Some("cargo test")]
    );
}

#[test]
fn stops_when_asked() {
    let dir = tempdir().unwrap();
    let mut count = 0;
    for_each_message(&sample_chat(dir.path()), &mut |_| {
        count += 1;
        false
    })
    .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn joins_older_parts_without_repeats() {
    let dir = tempdir().unwrap();
    let older = write_lines(dir.path(), "old.jsonl", &[user_line("u1", json!("one"))]);
    let newer = write_lines(
        dir.path(),
        "new.jsonl",
        &[user_line("u1", json!("one")), user_line("u2", json!("two"))],
    );
    let missing = dir.path().join("none.jsonl");
    let messages = read_chat(&[older.as_path(), missing.as_path(), newer.as_path()]);
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[1].text, "two");
}

#[test]
fn exports_markdown_with_headings_and_tools() {
    let dir = tempdir().unwrap();
    let messages = read_messages(&sample_chat(dir.path())).unwrap();
    let markdown = build_markdown("Login\nfix", "D:\\work", &messages);
    assert!(markdown.starts_with("# Login fix\n\nFolder `D:\\work`\n"));
    assert_eq!(markdown.matches("## Claude").count(), 1);
    assert!(markdown.contains("- Bash `cargo test`\n"));
}

#[test]
fn saves_under_a_safe_name_without_overwriting() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("out");
    let first = write_markdown(&target, "a/b: c?.", "one").unwrap();
    let second = write_markdown(&target, "a/b: c?.", "two").unwrap();
    assert_eq!(first.file_name().unwrap(), "a b c.md");
    assert_eq!(second.file_name().unwrap(), "a b c 2.md");
    assert_eq!(fs::read_to_string(first).unwrap(), "one");
    let reserved = write_markdown(&target, "con", "x").unwrap();
    assert_eq!(reserved.file_name().unwrap(), "chat con.md");
    let empty = write_markdown(&target, "***", "x").unwrap();
    assert_eq!(empty.file_name().unwrap(), "chat.md");
    let long = write_markdown(&target, &"ş".repeat(400), "x").unwrap();
    assert!(long.file_name().unwrap().len() < 200);
}

#[test]
fn finds_words_in_one_message_across_its_lines() {
    let dir = tempdir().unwrap();
    let chats = [chat("a", 1, sample_chat(dir.path()))];
    let found = search(&chats, &["BUTTON", "done"], 10);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].snippet, "The button is Done");
    assert!(search(&chats, &["login", "button"], 10).is_empty());
    assert!(search(&chats, &["secret"], 10).is_empty());
    assert!(search(&chats, &["hidden"], 10).is_empty());
    assert!(search(&chats, &[], 10).is_empty());
    let split = write_lines(
        dir.path(),
        "split.jsonl",
        &[
            claude_line("b1", "msg_9", text_block("alpha")),
            claude_line("b2", "msg_9", text_block("Ünlü \"beta\"")),
        ],
    );
    let chats = [chat("b", 1, split)];
    assert_eq!(search(&chats, &["alpha", "ünlü"], 10).len(), 1);
    assert_eq!(search(&chats, &["ÜNLÜ"], 10).len(), 1);
    assert_eq!(search(&chats, &["\"beta\""], 10).len(), 1);
}

#[test]
fn finds_changed_files_by_path() {
    let dir = tempdir().unwrap();
    let chats = [chat("a", 1, sample_chat(dir.path()))];
    let found = search(&chats, &["src\\auth.rs"], 10);
    assert_eq!(found.len(), 1);
    assert!(found[0].is_changed_file);
    assert_eq!(found[0].snippet, "Changed D:\\work\\src\\auth.rs");
}

#[test]
fn puts_newest_chats_first_and_keeps_the_limit() {
    let dir = tempdir().unwrap();
    let lines: Vec<Value> = (0..5)
        .map(|number| user_line(&format!("u{number}"), json!(format!("word {number}"))))
        .collect();
    let old = write_lines(dir.path(), "old.jsonl", &lines);
    let new = write_lines(dir.path(), "new.jsonl", &lines);
    let mut newest = chat("new", 20, new);
    newest.previous_transcripts.push(old.clone());
    let chats = [chat("old", 10, old), newest];
    let found = search(&chats, &["word"], 2);
    let indexes: Vec<usize> = found.iter().map(|item| item.chat_index).collect();
    assert_eq!(indexes, vec![1, 1, 0, 0]);
    assert_ne!(found[0].snippet, found[1].snippet);
    let stopped = search_chats(&chats, &["word".to_string()], 9, &AtomicBool::new(true));
    assert!(stopped.len() < 9);
    let json: Value = serde_json::from_str(&build_search_json(&chats, &found)).unwrap();
    assert_eq!(json[0]["chat_id"], "new");
    assert_eq!(json[0]["folder"], "D:\\work");
    assert_eq!(json[0]["role"], "you");
    assert_eq!(json[0]["at"], "2026-01-02T03:04:05Z");
}

fn usage_line(id: &str, model: &str, output: u64) -> Value {
    json!({"type": "assistant", "message": {"id": id, "model": model, "content": [],
        "usage": {"input_tokens": 1_000_000, "output_tokens": output,
            "cache_creation_input_tokens": 2_000_000, "cache_read_input_tokens": 1_000_000,
            "cache_creation": {"ephemeral_1h_input_tokens": 1_000_000}}}})
}

#[test]
fn counts_each_reply_once_with_its_last_values() {
    let dir = tempdir().unwrap();
    let main = write_lines(
        dir.path(),
        "s.jsonl",
        &[
            usage_line("msg_1", "claude-opus-5-6", 1),
            usage_line("msg_1", "claude-opus-5-6", 1_000_000),
        ],
    );
    write_lines(
        dir.path(),
        "s/subagents/agent-1.jsonl",
        &[flagged(
            usage_line("msg_2", "claude-new-9-9", 5),
            "isSidechain",
        )],
    );
    let usage = count_usage(&[main.as_path(), main.as_path()]);
    assert_eq!(usage.input, 2_000_000);
    assert_eq!(usage.output, 1_000_005);
    assert_eq!(usage.cache_write, 4_000_000);
    assert_eq!(usage.cache_read, 2_000_000);
    assert!((usage.cost_usd.unwrap() - 37.2).abs() < 0.001);
}

#[test]
fn leaves_cost_empty_for_unknown_models() {
    let dir = tempdir().unwrap();
    let path = write_lines(dir.path(), "s.jsonl", &[usage_line("msg_1", "other", 1)]);
    let usage = count_usage(&[path.as_path()]);
    assert_eq!(usage.cost_usd, None);
    assert_eq!(describe_usage(&usage), "4.0M tokens");
    let priced = Usage {
        input: 1_200_000,
        cost_usd: Some(3.4),
        ..Usage::default()
    };
    assert_eq!(describe_usage(&priced), "1.2M tokens, about $3.40");
}

fn write_big_chats(dir: &TempDir) -> Vec<Chat> {
    let filler = "the quick brown fox jumps over the lazy dog ".repeat(40);
    let result = json!([{"type": "tool_result", "tool_use_id": "toolu_1",
        "content": filler.repeat(4)}]);
    let block = [
        user_line("u", json!(filler)),
        claude_line("a", "msg_1", text_block(&filler)),
        user_line("r", result),
    ]
    .map(|line| format!("{line}\n"))
    .concat();
    let needle = user_line("n", json!("zebra crossing"));
    (0..100)
        .map(|number| {
            let path = dir.path().join(format!("{number}.jsonl"));
            let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
            for _ in 0..(2_000_000 / block.len() + 1) {
                file.write_all(block.as_bytes()).unwrap();
            }
            writeln!(file, "{needle}").unwrap();
            chat(&number.to_string(), number, path)
        })
        .collect()
}

#[test]
#[ignore]
fn times_a_search_over_200_mb() {
    let dir = tempdir().unwrap();
    let chats = write_big_chats(&dir);
    for words in [
        ["zebra", "crossing"],
        ["quick", "nothing"],
        ["quick", "dog"],
    ] {
        let start = Instant::now();
        let found = search(&chats, &words, 5);
        println!("{words:?} {} found in {:?}", found.len(), start.elapsed());
    }
}

#[test]
fn every_kind_of_i_finds_every_other_kind() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("chat.jsonl");
    let texts = [
        "trip to \u{130}stanbul",
        "k\u{131}rm\u{131}z\u{131}",
        "i\u{307}zmir",
        "MINI",
    ];
    let lines: Vec<String> = texts
        .iter()
        .map(|text| {
            serde_json::json!({"type": "user", "uuid": text, "message": {"role": "user", "content": text}})
                .to_string()
        })
        .collect();
    std::fs::write(&path, lines.join("\n")).unwrap();
    let chats = [chat("a", 1, path)];
    for (word, text) in ["istanbul", "kirmizi", "\u{130}zmir", "m\u{131}n\u{131}"]
        .iter()
        .zip(texts)
    {
        let found = search(&chats, &[word], 5);
        let snippets: Vec<&str> = found.iter().map(|hit| hit.snippet.as_str()).collect();
        assert_eq!(snippets, [text], "{word}");
    }
}
