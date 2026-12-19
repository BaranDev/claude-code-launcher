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
    raw.push_str(
        "{\"display\":\"cut\",\"timestamp\":9,\"project\":\"D:\\\\a\",\"sessionId\":\"aaaaaaaa-00",
    );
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
    assert_eq!(format_age_phrase(100_000, 90_000), "just now");
    assert_eq!(format_age_phrase(5 * 60_000, 0), "5m ago");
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
    let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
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

fn load_chats_whole_file(claude_dir: &Path, limit: usize) -> Vec<Chat> {
    let Ok(raw) = fs::read(claude_dir.join("history.jsonl")) else {
        return Vec::new();
    };
    let history = String::from_utf8_lossy(&raw);
    let transcripts = find_transcripts(claude_dir);
    let mut collector = Collector {
        limit,
        transcripts,
        drafts: Vec::new(),
        positions: HashMap::new(),
    };
    for line in history.lines().rev() {
        collector.take_line(line);
    }
    collector
        .drafts
        .into_iter()
        .filter_map(finish_draft)
        .collect()
}

fn describe(chats: &[Chat]) -> String {
    format!("{chats:?}")
}

fn two_session_dir(history_text: &str) -> TempDir {
    let dir = write_claude_dir(&[], &[(ID_A, "{}\n"), (ID_B, "{}\n")]);
    fs::write(dir.path().join("history.jsonl"), history_text).unwrap();
    dir
}

fn sample_lines() -> Vec<String> {
    vec![
        history_line(ID_A, "D:\\a", 1, "first prompt \u{e7}\u{1f600} wide"),
        history_line(ID_B, "D:\\b", 2, "second"),
        history_line(ID_A, "D:\\a", 3, "third prompt"),
        "{\"sessionId\":\"".to_string() + ID_B + "\",\"display\":\"cut",
        history_line(ID_B, "D:\\b", 4, "fourth"),
    ]
}

#[test]
fn small_blocks_split_lines_and_characters_without_changing_the_result() {
    let text = sample_lines().join("\n") + "\n";
    let dir = two_session_dir(&text);
    let expected = describe(&load_chats_whole_file(dir.path(), 10));
    for block in [1, 2, 3, 7, 16, 64, 1000] {
        let streamed = load_chats_in_blocks(dir.path(), 10, block);
        assert_eq!(describe(&streamed), expected, "block size {block}");
    }
}

#[test]
fn a_block_boundary_is_not_a_truncated_line() {
    let text = sample_lines().join("\n") + "\n";
    let dir = two_session_dir(&text);
    let chats = load_chats_in_blocks(dir.path(), 10, 10);
    let a = chats.iter().find(|chat| chat.id == ID_A).unwrap();
    assert_eq!(a.count, 2);
    assert_eq!(a.prompts[1], "first prompt \u{e7}\u{1f600} wide");
}

#[test]
fn a_file_whose_size_is_a_multiple_of_the_block_size_loads_the_same() {
    let line = history_line(ID_A, "D:\\a", 1, "x");
    let text = format!("{line}\n{line}\n");
    let block = line.len() + 1;
    assert!(text.len().is_multiple_of(block));
    let dir = two_session_dir(&text);
    let streamed = load_chats_in_blocks(dir.path(), 10, block);
    assert_eq!(streamed[0].count, 2);
    assert_eq!(
        describe(&streamed),
        describe(&load_chats_whole_file(dir.path(), 10))
    );
}

#[test]
fn crlf_line_endings_load_the_same() {
    let text = sample_lines().join("\r\n") + "\r\n";
    let dir = two_session_dir(&text);
    let expected = describe(&load_chats_whole_file(dir.path(), 10));
    for block in [3, 9, 1000] {
        let streamed = load_chats_in_blocks(dir.path(), 10, block);
        assert_eq!(describe(&streamed), expected, "block size {block}");
    }
}

#[test]
fn a_last_line_without_a_newline_still_counts() {
    let text = sample_lines().join("\n");
    let dir = two_session_dir(&text);
    let streamed = load_chats_in_blocks(dir.path(), 10, 11);
    assert_eq!(
        describe(&streamed),
        describe(&load_chats_whole_file(dir.path(), 10))
    );
    assert_eq!(streamed.iter().find(|c| c.id == ID_B).unwrap().count, 2);
}

#[test]
fn streaming_matches_the_whole_file_loader_on_two_megabytes() {
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("projects/demo");
    fs::create_dir_all(&project).unwrap();
    let ids: Vec<String> = (0..60)
        .map(|index| format!("aaaaaaaa-0000-0000-0000-{index:012}"))
        .collect();
    for id in &ids {
        fs::write(project.join(format!("{id}.jsonl")), "{}\n").unwrap();
    }
    let mut text = String::new();
    let mut number = 0usize;
    while text.len() < 2 * 1024 * 1024 {
        let id = &ids[(number * 7 + number / 3) % ids.len()];
        text.push_str(&history_line(
            id,
            "D:\\p",
            number as i64,
            &format!("prompt {number} {}", "w ".repeat(number % 40)),
        ));
        text.push('\n');
        if number.is_multiple_of(50) {
            text.push_str("not json at all\n\n");
        }
        number += 1;
    }
    fs::write(dir.path().join("history.jsonl"), &text).unwrap();
    let expected = load_chats_whole_file(dir.path(), 50);
    assert_eq!(expected.len(), 50);
    for block in [HISTORY_BLOCK_BYTES, 4099] {
        let streamed = load_chats_in_blocks(dir.path(), 50, block);
        assert_eq!(
            describe(&streamed),
            describe(&expected),
            "block size {block}"
        );
    }
}

#[test]
fn a_multi_megabyte_single_line_loads_in_linear_time() {
    let giant = history_line(ID_C, "D:\\c", 5, &"x".repeat(24 * 1024 * 1024));
    let lines = vec![
        history_line(ID_A, "D:\\a", 1, "before"),
        giant,
        history_line(ID_B, "D:\\b", 2, "after"),
    ];
    let dir = write_claude_dir(&lines, &[(ID_A, "{}\n"), (ID_B, "{}\n")]);
    let started = std::time::Instant::now();
    let chats = load_chats(dir.path(), 10);
    let elapsed = started.elapsed();
    println!("loaded 24 MB line in {elapsed:?}");
    assert_eq!(chats.len(), 2);
    assert_eq!(chats[0].id, ID_B);
    assert_eq!(chats[1].id, ID_A);
    assert!(elapsed.as_secs() < 3, "took {elapsed:?}");
}

#[test]
fn a_line_cut_off_right_after_the_session_id_is_skipped() {
    let cut = format!("{{\"sessionId\":\"{ID_A}\"");
    let text = format!("{}\n{cut}", history_line(ID_B, "D:\\b", 2, "kept"));
    let dir = two_session_dir(&text);
    let chats = load_chats(dir.path(), 10);
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, ID_B);
}

#[test]
fn a_session_whose_transcript_was_deleted_is_dropped() {
    let lines = vec![
        history_line(ID_A, "D:\\a", 1, "gone"),
        history_line(ID_B, "D:\\b", 2, "stays"),
    ];
    let dir = write_claude_dir(&lines, &[(ID_A, "{}\n"), (ID_B, "{}\n")]);
    let transcripts = find_transcripts(dir.path());
    fs::remove_file(&transcripts[ID_A]).unwrap();
    let mut collector = Collector {
        limit: 10,
        transcripts,
        drafts: Vec::new(),
        positions: HashMap::new(),
    };
    for line in lines.iter().rev() {
        collector.take_line(line);
    }
    let chats: Vec<Chat> = collector
        .drafts
        .into_iter()
        .filter_map(finish_draft)
        .collect();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, ID_B);
}
