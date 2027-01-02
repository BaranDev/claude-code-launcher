use super::*;
use crate::chats::rename::rename_chat;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tempfile::TempDir;

fn session_id(number: usize) -> String {
    format!("{number:08x}-0000-0000-0000-{number:012x}")
}

fn history_line(id: &str, project: &str, timestamp: i64, display: &str) -> String {
    let project = serde_json::to_string(project).unwrap();
    let display = serde_json::to_string(display).unwrap();
    format!(
        "{{\"display\":{display},\"timestamp\":{timestamp},\"project\":{project},\"sessionId\":\"{id}\"}}"
    )
}

fn write_history(claude: &Path, lines: &[String]) {
    fs::write(claude.join("history.jsonl"), lines.join("\n") + "\n").unwrap();
}

fn append_history(claude: &Path, lines: &[String]) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(claude.join("history.jsonl"))
        .unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
}

fn transcript_path(claude: &Path, id: &str) -> PathBuf {
    claude
        .join("projects")
        .join("demo")
        .join(format!("{id}.jsonl"))
}

fn write_transcript(claude: &Path, id: &str, body: &str) {
    let project = claude.join("projects").join("demo");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join(format!("{id}.jsonl")), body).unwrap();
}

fn fixture(session_count: usize) -> TempDir {
    let claude = TempDir::new().unwrap();
    let lines: Vec<String> = (1..=session_count)
        .map(|number| {
            history_line(
                &session_id(number),
                &format!("D:\\work\\p{number}"),
                number as i64 * 1000,
                &format!("Prompt {number}"),
            )
        })
        .collect();
    write_history(claude.path(), &lines);
    for number in 1..=session_count {
        write_transcript(claude.path(), &session_id(number), "{\"type\":\"user\"}\n");
    }
    claude
}

fn load(claude: &Path, cache: &Path) -> Vec<Chat> {
    load_indexed_chats(claude, cache, &IndexProgress::default())
}

fn summarize(chats: &[Chat]) -> Vec<(String, String, usize, i64, Vec<String>)> {
    chats
        .iter()
        .map(|chat| {
            (
                chat.id.clone(),
                chat.title.clone(),
                chat.count,
                chat.ts_ms,
                chat.prompts.clone(),
            )
        })
        .collect()
}

fn assert_same_chats(actual: &[Chat], expected: &[Chat]) {
    assert_eq!(summarize(actual), summarize(expected));
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

#[test]
fn first_load_indexes_every_chat_without_a_limit() {
    let claude = fixture(120);
    let cache = TempDir::new().unwrap();
    let progress = IndexProgress::default();
    let chats = load_indexed_chats(claude.path(), cache.path(), &progress);
    assert_eq!(chats.len(), 120);
    assert_eq!(chats[0].id, session_id(120));
    assert_eq!(chats[119].id, session_id(1));
    assert!(cache.path().join("chat-index.json").exists());
    assert_eq!(progress.total.load(Ordering::Relaxed), 120);
    assert_eq!(progress.done.load(Ordering::Relaxed), 120);
}

#[test]
fn second_load_reads_only_new_history_lines() {
    let claude = fixture(3);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    append_history(
        claude.path(),
        &[
            history_line(&session_id(2), "D:\\work\\p2", 5000, "follow up"),
            history_line(&session_id(9), "D:\\work\\p9", 9000, "brand new"),
        ],
    );
    write_transcript(claude.path(), &session_id(9), "{\"type\":\"user\"}\n");
    let progress = IndexProgress::default();
    let chats = load_indexed_chats(claude.path(), cache.path(), &progress);
    assert_eq!(chats.len(), 4);
    let followed = chats.iter().find(|chat| chat.id == session_id(2)).unwrap();
    assert_eq!(followed.count, 2);
    assert!(chats.iter().any(|chat| chat.id == session_id(9)));
    assert_eq!(progress.total.load(Ordering::Relaxed), 1);
}

#[test]
fn a_rename_updates_the_same_entry() {
    let claude = fixture(2);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    rename_chat(
        &transcript_path(claude.path(), &session_id(1)),
        &session_id(1),
        "Renamed chat",
    )
    .unwrap();
    let chats = load(claude.path(), cache.path());
    assert_eq!(chats.len(), 2);
    let renamed: Vec<&Chat> = chats
        .iter()
        .filter(|chat| chat.id == session_id(1))
        .collect();
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].title, "Renamed chat");
}

#[test]
fn shrunk_history_rebuilds_from_scratch() {
    let claude = fixture(5);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    write_history(
        claude.path(),
        &[history_line(&session_id(4), "D:\\work\\p4", 4000, "short")],
    );
    let rebuilt = load(claude.path(), cache.path());
    let fresh_cache = TempDir::new().unwrap();
    let fresh = load(claude.path(), fresh_cache.path());
    assert_eq!(rebuilt.len(), 1);
    assert_same_chats(&rebuilt, &fresh);
}

#[test]
fn deleted_transcript_drops_its_chat() {
    let claude = fixture(3);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    fs::remove_file(transcript_path(claude.path(), &session_id(2))).unwrap();
    let chats = load(claude.path(), cache.path());
    let ids: Vec<&str> = chats.iter().map(|chat| chat.id.as_str()).collect();
    assert_eq!(ids, vec![session_id(3).as_str(), session_id(1).as_str()]);
}

#[test]
fn corrupt_or_old_index_rebuilds_quietly() {
    let claude = fixture(4);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    let index_path = cache.path().join("chat-index.json");
    fs::write(&index_path, "not json").unwrap();
    assert_eq!(load(claude.path(), cache.path()).len(), 4);
    fs::write(&index_path, "{\"version\":0}").unwrap();
    assert_eq!(load(claude.path(), cache.path()).len(), 4);
}

#[test]
fn prompts_titles_and_details_come_from_history_and_transcripts() {
    let claude = TempDir::new().unwrap();
    write_history(
        claude.path(),
        &[
            history_line(&session_id(1), "D:\\a", 10, "first prompt"),
            history_line(&session_id(2), "D:\\b", 20, "[Pasted text]"),
            history_line(&session_id(1), "D:\\c", 30, "  spaced \n  prompt  "),
            history_line(&session_id(2), "D:\\b", 40, "/clear"),
            history_line(&session_id(3), "D:\\d", 50, ""),
            format!("{{\"sessionId\":\"{}\", broken", session_id(2)),
            history_line(&session_id(2), "D:\\b", 60, "real typed"),
            history_line(&session_id(4), "D:\\e", 70, "no transcript"),
        ],
    );
    write_transcript(
        claude.path(),
        &session_id(1),
        "{\"customTitle\":\"Named\",\"gitBranch\":\"main\",\"model\":\"claude-opus-5-5\"}\n",
    );
    write_transcript(claude.path(), &session_id(2), "{}\n");
    write_transcript(claude.path(), &session_id(3), "{\"gitBranch\":\"dev\"}\n");
    let cache = TempDir::new().unwrap();
    let chats = load(claude.path(), cache.path());
    let as_owned = |prompts: &[&str]| prompts.iter().map(|text| text.to_string()).collect();
    let mut expected: Vec<(String, String, usize, i64, Vec<String>)> = vec![
        (
            session_id(2),
            "real typed".to_string(),
            3,
            60,
            as_owned(&["real typed", "/clear", "[Pasted text]"]),
        ),
        (session_id(3), "(untitled)".to_string(), 1, 50, Vec::new()),
        (
            session_id(1),
            "Named".to_string(),
            2,
            30,
            as_owned(&["spaced prompt", "first prompt"]),
        ),
    ];
    assert_eq!(summarize(&chats), expected);
    assert_eq!(chats[2].dir, "D:\\c");
    assert_eq!(chats[2].model.as_deref(), Some("Opus 5.5"));
    assert_eq!(chats[1].branch.as_deref(), Some("dev"));
    append_history(
        claude.path(),
        &[history_line(&session_id(3), "D:\\d", 80, "later")],
    );
    let mut later = expected.remove(1);
    later.1 = "later".to_string();
    later.2 = 2;
    later.3 = 80;
    later.4 = as_owned(&["later"]);
    expected.insert(0, later);
    assert_eq!(summarize(&load(claude.path(), cache.path())), expected);
}

#[test]
fn history_before_the_transcript_exists_is_kept() {
    let claude = TempDir::new().unwrap();
    let cache = TempDir::new().unwrap();
    let id = session_id(7);
    write_history(
        claude.path(),
        &[history_line(&id, "D:\\work\\early", 1000, "first prompt")],
    );
    assert!(load(claude.path(), cache.path()).is_empty());
    write_transcript(claude.path(), &id, "{}\n");
    append_history(
        claude.path(),
        &[history_line(&id, "D:\\work\\early", 2000, "second prompt")],
    );
    let chats = load(claude.path(), cache.path());
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].count, 2);
    assert_eq!(chats[0].prompts, vec!["second prompt", "first prompt"]);
}

#[test]
fn a_last_line_without_newline_counts_once_and_a_half_line_waits() {
    let claude = TempDir::new().unwrap();
    let cache = TempDir::new().unwrap();
    let id = session_id(9);
    write_transcript(claude.path(), &id, "{}\n");
    let first = history_line(&id, "D:\\work\\tail", 1000, "complete without newline");
    fs::write(claude.path().join("history.jsonl"), &first).unwrap();
    assert_eq!(load(claude.path(), cache.path())[0].count, 1);
    let second = history_line(&id, "D:\\work\\tail", 2000, "second");
    let half = &second[..second.len() / 2];
    let mut file = OpenOptions::new()
        .append(true)
        .open(claude.path().join("history.jsonl"))
        .unwrap();
    write!(file, "\n{half}").unwrap();
    assert_eq!(load(claude.path(), cache.path())[0].count, 1);
    writeln!(file, "{}", &second[second.len() / 2..]).unwrap();
    let chats = load(claude.path(), cache.path());
    assert_eq!(chats[0].count, 2);
    assert_eq!(chats[0].prompts[0], "second");
}

#[test]
fn an_unchanged_index_is_not_written_again() {
    let claude = fixture(3);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    let index_path = cache.path().join("chat-index.json");
    let long_ago = std::time::SystemTime::UNIX_EPOCH;
    fs::File::options()
        .write(true)
        .open(&index_path)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    let read_modified = || fs::metadata(&index_path).unwrap().modified().unwrap();
    let kept = read_modified();
    assert_eq!(load(claude.path(), cache.path()).len(), 3);
    assert_eq!(read_modified(), kept);
    append_history(
        claude.path(),
        &[history_line(&session_id(1), "D:\\work\\p1", 9000, "more")],
    );
    load(claude.path(), cache.path());
    assert_ne!(read_modified(), kept);
}

#[test]
fn a_cleared_history_resets_the_saved_index() {
    let claude = fixture(3);
    let cache = TempDir::new().unwrap();
    load(claude.path(), cache.path());
    fs::write(claude.path().join("history.jsonl"), "").unwrap();
    assert!(load(claude.path(), cache.path()).is_empty());
    let lines: Vec<String> = (1..=9)
        .map(|number| history_line(&session_id(1), "D:\\work\\p1", number, "again"))
        .collect();
    write_history(claude.path(), &lines);
    assert_eq!(load(claude.path(), cache.path())[0].count, 9);
}

#[test]
fn an_index_from_an_older_version_keeps_the_names_of_deleted_chats() {
    let (claude, cache) = (fixture(2), TempDir::new().unwrap());
    rename_chat(
        &transcript_path(claude.path(), &session_id(1)),
        &session_id(1),
        "My old name",
    )
    .unwrap();
    load(claude.path(), cache.path());
    let index = cache.path().join(INDEX_FILE);
    let text = fs::read_to_string(&index).unwrap();
    fs::write(&index, text.replace("\"has_continued_links\":true,", "")).unwrap();
    fs::remove_file(transcript_path(claude.path(), &session_id(1))).unwrap();
    assert_eq!(load(claude.path(), cache.path()).len(), 1);
    let deleted = load_deleted_chats(claude.path(), cache.path(), cache.path());
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].title, "My old name");
    assert_eq!(deleted[0].prompts, vec!["Prompt 1"]);
    assert!(!deleted[0].is_in_trash);
}

#[test]
fn a_chat_in_the_trash_is_listed_as_restorable() {
    let (claude, cache) = (fixture(1), TempDir::new().unwrap());
    let chat = load(claude.path(), cache.path()).remove(0);
    let launcher = TempDir::new().unwrap();
    crate::chats::trash::move_to_trash(launcher.path(), &chat, 0).unwrap();
    assert!(load(claude.path(), cache.path()).is_empty());
    let deleted = load_deleted_chats(claude.path(), cache.path(), launcher.path());
    assert!(deleted[0].is_in_trash);
    crate::chats::trash::restore_from_trash(launcher.path(), &chat.id).unwrap();
    assert_eq!(load(claude.path(), cache.path()).len(), 1);
}

#[test]
fn deleting_a_chat_sent_to_the_background_removes_all_of_it() {
    let (claude, cache) = (fixture(1), TempDir::new().unwrap());
    let launcher = TempDir::new().unwrap();
    let (old, new) = (session_id(1), session_id(9));
    write_transcript(
        claude.path(),
        &old,
        &format!(
            "{{\"type\":\"assistant\"}}\n{{\"type\":\"continued-in\",\"sessionId\":\"{old}\",\"continuedInSessionId\":\"{new}\"}}\n"
        ),
    );
    let waiting = load(claude.path(), cache.path());
    assert_eq!(waiting[0].continued_in.as_deref(), Some(new.as_str()));
    write_transcript(claude.path(), &new, "{\"type\":\"user\"}\n");
    let chat = load(claude.path(), cache.path()).remove(0);
    crate::chats::trash::move_to_trash(launcher.path(), &chat, 0).unwrap();
    assert!(load(claude.path(), cache.path()).is_empty());
    let deleted = load_deleted_chats(claude.path(), cache.path(), launcher.path());
    assert_eq!(deleted.len(), 1);
    assert!(deleted[0].is_in_trash);
    assert_eq!(deleted[0].prompts, ["Prompt 1"]);
    crate::chats::trash::restore_from_trash(launcher.path(), &new).unwrap();
    let restored = load(claude.path(), cache.path());
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].previous_ids, [old]);
}

#[test]
fn a_session_with_only_commands_is_not_a_lost_chat() {
    let (claude, cache) = (fixture(1), TempDir::new().unwrap());
    append_history(
        claude.path(),
        &[history_line(&session_id(7), "D:\\work", 5, "/exit")],
    );
    load(claude.path(), cache.path());
    assert!(load_deleted_chats(claude.path(), cache.path(), cache.path()).is_empty());
}

#[test]
fn a_chat_sent_to_the_background_shows_once() {
    let (claude, cache) = (fixture(1), TempDir::new().unwrap());
    let (old, new) = (session_id(1), session_id(9));
    write_transcript(
        claude.path(),
        &old,
        &format!(
            "{{\"type\":\"assistant\"}}\n{{\"type\":\"continued-in\",\"sessionId\":\"{old}\",\"continuedInSessionId\":\"{new}\"}}\n"
        ),
    );
    write_transcript(claude.path(), &new, "{\"type\":\"user\"}\n");
    for _ in 0..2 {
        let chats = load(claude.path(), cache.path());
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].id, new);
        assert_eq!(chats[0].title, "Prompt 1");
        assert_eq!(chats[0].previous_ids, vec![old.clone()]);
    }
}

#[test]
fn a_chat_stays_when_its_file_cannot_be_read_for_a_moment() {
    let claude = fixture(1);
    let id = session_id(1);
    let transcript = transcript_path(claude.path(), &id);
    let entry = IndexEntry {
        tail_title: Some("My name".to_string()),
        transcript_size: 7,
        ..IndexEntry::default()
    };
    let mut index = IndexFile {
        version: 1,
        has_continued_links: true,
        history_offset: 0,
        entries: [(id.clone(), entry)].into(),
    };
    fs::remove_file(&transcript).unwrap();
    fs::create_dir(&transcript).unwrap();
    refresh_entry(&mut index, &id, &transcript);
    assert_eq!(index.entries[&id].transcript_size, 7);
    fs::remove_dir(&transcript).unwrap();
    fs::write(&transcript, "{}\n").unwrap();
    refresh_entry(&mut index, &id, &transcript);
    assert_eq!(index.entries[&id].transcript_size, 3);
    assert_eq!(index.entries[&id].tail_title.as_deref(), Some("My name"));
    fs::remove_file(&transcript).unwrap();
    refresh_entry(&mut index, &id, &transcript);
    assert!(index.entries.is_empty());
}
