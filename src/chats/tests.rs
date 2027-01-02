use super::index::{IndexProgress, load_indexed_chats};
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

pub(super) fn load_chats(claude_dir: &Path) -> Vec<Chat> {
    let cache = TempDir::new().unwrap();
    load_indexed_chats(claude_dir, cache.path(), &IndexProgress::default())
}

#[test]
fn loads_newest_first() {
    let history = vec![
        history_line(ID_A, "D:\\a", 1, "one"),
        history_line(ID_B, "D:\\b", 2, "two"),
        history_line(ID_C, "D:\\c", 3, "three"),
    ];
    let dir = write_claude_dir(&history, &[(ID_A, "{}\n"), (ID_B, "{}\n"), (ID_C, "{}\n")]);
    let chats = load_chats(dir.path());
    let ids: Vec<&str> = chats.iter().map(|chat| chat.id.as_str()).collect();
    assert_eq!(ids, vec![ID_C, ID_B, ID_A]);
}

#[test]
fn skips_sessions_without_transcript() {
    let history = vec![
        history_line(ID_A, "D:\\a", 1, "one"),
        history_line(ID_B, "D:\\b", 2, "two"),
    ];
    let dir = write_claude_dir(&history, &[(ID_A, "{}\n")]);
    let chats = load_chats(dir.path());
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, ID_A);
}

#[test]
fn keeps_all_prompts_newest_first() {
    let history: Vec<String> = (1..=7)
        .map(|number| history_line(ID_A, "D:\\a", number, &format!("Prompt  {number}")))
        .collect();
    let dir = write_claude_dir(&history, &[(ID_A, "{}\n")]);
    let chat = &load_chats(dir.path())[0];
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
    let chat = &load_chats(dir.path())[0];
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
    let chats = load_chats(dir.path());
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
    let chats = load_chats(dir.path());
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].prompts, vec!["valid"]);
}

#[test]
fn missing_history_gives_empty() {
    assert!(load_chats(Path::new("Z:/nope")).is_empty());
}

#[test]
fn leaf_works_for_windows_and_unix_paths() {
    let history = vec![
        history_line(ID_A, "D:\\git clones\\vee\\", 1, "a"),
        history_line(ID_B, "/home/me/code/", 2, "b"),
        history_line(ID_C, "", 3, "c"),
    ];
    let dir = write_claude_dir(&history, &[(ID_A, "{}\n"), (ID_B, "{}\n"), (ID_C, "{}\n")]);
    let chats = load_chats(dir.path());
    assert_eq!(chats[0].leaf, "");
    assert_eq!(chats[1].leaf, "code");
    assert_eq!(chats[2].leaf, "vee");
}

#[test]
fn formats() {
    assert_eq!(pretty_model("claude-sonnet-4-6-20250101"), "Sonnet 4.6");
    assert_eq!(pretty_model("claude-sonnet-4-6[1m]"), "Sonnet 4.6");
    assert_eq!(pretty_model("claude-opus-4-1m"), "Opus 4.1");
    assert_eq!(pretty_model("claude-sonnet-4-20250514"), "Sonnet 4");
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

fn describe(chats: &[Chat]) -> String {
    let without_folders: Vec<Chat> = chats
        .iter()
        .cloned()
        .map(|chat| Chat {
            transcript: PathBuf::new(),
            modified_ms: 0,
            ..chat
        })
        .collect();
    format!("{without_folders:?}")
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
fn a_multi_megabyte_single_line_loads_in_linear_time() {
    let giant = history_line(ID_C, "D:\\c", 5, &"x".repeat(4 * 1024 * 1024));
    let lines = vec![
        history_line(ID_A, "D:\\a", 1, "before"),
        giant,
        history_line(ID_B, "D:\\b", 2, "after"),
    ];
    let dir = write_claude_dir(&lines, &[(ID_A, "{}\n"), (ID_B, "{}\n")]);
    let started = std::time::Instant::now();
    let chats = load_chats(dir.path());
    let elapsed = started.elapsed();
    println!("loaded 4 MB line in {elapsed:?}");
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
    let chats = load_chats(dir.path());
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, ID_B);
}

#[test]
fn line_endings_do_not_change_the_result() {
    let expected = load_chats(two_session_dir(&(sample_lines().join("\n") + "\n")).path());
    let counts: Vec<(&str, usize)> = expected
        .iter()
        .map(|chat| (chat.id.as_str(), chat.count))
        .collect();
    assert_eq!(counts, [(ID_B, 2), (ID_A, 2)]);
    assert_eq!(expected[1].prompts[1], "first prompt \u{e7}\u{1f600} wide");
    for text in [
        sample_lines().join("\r\n") + "\r\n",
        sample_lines().join("\n"),
    ] {
        let chats = load_chats(two_session_dir(&text).path());
        assert_eq!(describe(&chats), describe(&expected));
    }
}

#[test]
fn a_chat_opens_with_the_part_that_has_its_messages() {
    let project = tempfile::tempdir().unwrap();
    let put = |id: &str, line: &str| {
        let path = project.path().join(format!("{id}.jsonl"));
        std::fs::write(&path, line).unwrap();
        path
    };
    let title = r#"{"type":"ai-title","aiTitle":"say two"}"#;
    let typed = r#"{"type":"user","message":{"content":"say two"}}"#;
    let mut chat = Chat {
        id: "new".to_string(),
        transcript: put("new", title),
        previous_ids: vec!["middle".to_string(), "first".to_string()],
        previous_transcripts: vec![put("middle", title), put("first", typed)],
        ..Chat::default()
    };
    assert_eq!(chat.find_id_with_messages(), "first");
    chat.previous_transcripts[1] = put("first", title);
    assert_eq!(chat.find_id_with_messages(), "new");
    chat.transcript = put("new", typed);
    assert_eq!(chat.find_id_with_messages(), "new");
}

#[test]
fn a_chat_id_that_looks_like_a_command_option_is_never_used() {
    let option = "--dangerously-skip-permissions";
    let link = format!(r#"{{"type":"continued-in","continuedInSessionId":"{option}"}}"#);
    let user = r#"{"type":"user","message":{"content":"hi"}}"#;
    let history = [
        history_line(ID_A, "D:\\a", 1, "one"),
        history_line(option, "D:\\a", 2, "two"),
    ];
    let transcripts = [(ID_A, link.as_str()), (option, user)];
    let dir = write_claude_dir(&history, &transcripts);
    let chats = load_chats(dir.path());
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, ID_A);
    assert_eq!(chats[0].continued_in, None);
}
