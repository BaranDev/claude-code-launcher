use std::fs;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use crate::log::*;

const FULL_LOG_BYTES: usize = 512 * 1024;

fn write_log(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_timestamp_is_utc_iso_text() {
    let now = UNIX_EPOCH + Duration::from_secs(1_797_861_804);
    assert_eq!(format_timestamp(now), "2026-12-21T14:03:24Z");
    assert_eq!(format_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
}

#[test]
fn log_event_writes_one_timestamped_line() {
    let dir = tempfile::tempdir().unwrap();
    let now = UNIX_EPOCH + Duration::from_secs(1_797_861_804);
    append_event(dir.path(), "new_chat", None, now).unwrap();
    let text = fs::read_to_string(find_log_path(dir.path())).unwrap();
    assert_eq!(text, "2026-12-21T14:03:24Z new_chat\n");
}

#[test]
fn an_empty_launcher_dir_logs_nothing() {
    log_event(Path::new(""), "new_chat");
    assert!(!Path::new("logs").exists());
}

#[test]
fn a_full_log_rotates_to_the_old_name_and_a_new_file_starts() {
    let dir = tempfile::tempdir().unwrap();
    let path = find_log_path(dir.path());
    write_log(&path, &"x".repeat(FULL_LOG_BYTES));
    append_event(dir.path(), "favorite group", None, UNIX_EPOCH).unwrap();
    let rotated = fs::metadata(path.with_file_name("launcher.log.1")).unwrap();
    assert_eq!(rotated.len(), FULL_LOG_BYTES as u64);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "1970-01-01T00:00:00Z favorite group\n"
    );
}

#[test]
fn a_log_under_the_limit_is_not_rotated() {
    let dir = tempfile::tempdir().unwrap();
    let path = find_log_path(dir.path());
    write_log(&path, "small\n");
    append_event(dir.path(), "view chats", None, UNIX_EPOCH).unwrap();
    assert!(!path.with_file_name("launcher.log.1").exists());
    assert!(fs::read_to_string(&path).unwrap().starts_with("small\n"));
}

#[test]
fn the_home_path_is_written_as_a_tilde() {
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let event = format!("start skin={}", home.path().join(".claude").display());
    append_event(dir.path(), &event, Some(home.path()), UNIX_EPOCH).unwrap();
    let text = fs::read_to_string(find_log_path(dir.path())).unwrap();
    assert!(text.contains("~"));
    assert!(!text.contains(&home.path().display().to_string()));
}

#[test]
fn the_forward_slash_home_path_is_written_as_a_tilde() {
    let home = Path::new("C:\\Users\\someone");
    assert_eq!(
        redact_home("chat_wrap_failed C:/Users/someone/proj", Some(home)),
        "chat_wrap_failed ~/proj"
    );
}

#[test]
fn newlines_in_an_event_stay_on_one_line() {
    assert_eq!(redact_home("error a\nb\r\nc", None), "error a b  c");
}

#[test]
fn ids_are_cut_to_eight_characters() {
    assert_eq!(shorten_id("0123456789abcdef"), "01234567");
    assert_eq!(shorten_id("abc"), "abc");
}

#[test]
fn recent_lines_span_the_rotated_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = find_log_path(dir.path());
    write_log(&path.with_file_name("launcher.log.1"), "a\nb\n");
    write_log(&path, "c\nd\n");
    assert_eq!(read_recent_log(dir.path(), 3), vec!["b", "c", "d"]);
}

#[test]
fn recent_lines_of_a_missing_log_are_empty() {
    let dir = tempfile::tempdir().unwrap();
    assert!(read_recent_log(dir.path(), 5).is_empty());
}

#[test]
fn values_are_percent_encoded() {
    assert_eq!(encode_percent("a b&c#d\ne"), "a%20b%26c%23d%0Ae");
    assert_eq!(encode_percent("v1.2-3_x~"), "v1.2-3_x~");
}

#[test]
fn the_issue_url_carries_the_template_and_fields() {
    let url = build_issue_url("1.1.2", "windows", "wt", "Night Sky", &[]);
    assert!(url.starts_with(
        "https://github.com/BaranDev/claude-code-launcher/issues/new?template=bug_report.yml&version=1.1.2&environment="
    ));
    assert!(url.ends_with("&logs="));
    assert!(url.contains("Night%20Sky"));
}

#[test]
fn the_issue_url_keeps_the_newest_lines_within_the_limit() {
    let lines: Vec<String> = (0..40_000)
        .map(|index| format!("2026-12-21T14:03:24Z line {index:06} padding padding padding"))
        .collect();
    let url = build_issue_url("1.1.2", "windows", "wt", "Night Sky", &lines);
    assert!(url.len() <= 7000);
    assert!(url.contains(&encode_percent("line 039999")));
    assert!(!url.contains(&encode_percent("line 000000")));
}

#[test]
fn the_issue_url_stays_within_the_limit_for_a_large_log() {
    let lines = vec!["x".repeat(100); 20_000];
    assert!(build_issue_url("1.1.2", "windows", "wt", "Sky", &lines).len() <= 7000);
}

#[test]
fn the_issue_form_has_the_six_fields_and_the_bug_title_and_label() {
    let form = include_str!("../.github/ISSUE_TEMPLATE/bug_report.yml");
    for field in [
        "what",
        "steps",
        "expected",
        "version",
        "environment",
        "logs",
    ] {
        assert!(form.contains(&format!("id: {field}")), "missing {field}");
    }
    assert!(form.contains("title: \"[bug] \""));
    assert!(form.contains("labels: [\"bug\"]"));
}
