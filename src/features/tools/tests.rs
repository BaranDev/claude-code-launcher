use std::path::Path;

use super::answer::{has_typed_text, is_message_box_empty};
use super::changes::build_change_lines;
use super::list_screen::{ListEntry, ListScreen, place_list, step_selection};
use super::pack_screen::build_pack_name;
use super::reader_screen::build_chat_lines;
use super::text_view::{LineKind, find_next_line, wrap_into};
use super::undo_screen::list_snapshot_entries;
use super::unpack_screen::{describe_item, guess_folder};
use crate::pack::{Change, PackWhat, UnpackItem};
use crate::skin::Colors;
use crate::term::{ColorMode, Painter};
use crate::transcript::reader::{Message, Role, ToolUse};
use crate::undo::Snapshot;

fn rows(texts: &[&str]) -> Vec<String> {
    texts.iter().map(ToString::to_string).collect()
}

fn message(role: Role, text: &str) -> Message {
    Message {
        role,
        text: text.to_string(),
        at_ms: None,
        uuid: None,
        tools: Vec::new(),
    }
}

#[test]
fn the_selection_skips_headings_and_wraps() {
    let entries = vec![
        ListEntry::new("a", ""),
        ListEntry::heading("more"),
        ListEntry::new("b", ""),
    ];
    assert_eq!(step_selection(&entries, 0, 1), 2);
    assert_eq!(step_selection(&entries, 2, 1), 0);
    assert_eq!(step_selection(&entries, 0, -1), 2);
}

#[test]
fn a_list_shows_its_keys_and_keeps_the_selection_in_view() {
    let screen = ListScreen {
        title: "TOOLS",
        intro: vec!["pick one".to_string()],
        entries: (0..60)
            .map(|number| ListEntry::new(format!("entry {number}"), "note"))
            .collect(),
        enter_label: "open",
        keys: vec![('o', "turn off")],
    };
    let painter = Painter::new(ColorMode::TrueColor, true);
    let placed = place_list(&screen, 59, (80, 20), &Colors::default(), &painter);
    let text = placed.rows.join("\n");
    assert!(text.contains("entry 59"));
    assert!(!text.contains("entry 1 "));
    assert!(text.contains("enter open   o turn off   esc back"));
}

#[test]
fn a_chat_reads_as_names_text_and_tools() {
    let mut answer = message(Role::Claude, "a long answer that needs two lines");
    answer.tools.push(ToolUse {
        name: "Edit".to_string(),
        target: Some("src/login.rs".to_string()),
    });
    let lines = build_chat_lines(&[message(Role::You, "hi"), answer], 20);
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts[0], "You");
    assert_eq!(texts[1], "hi");
    assert_eq!(texts[3], "Claude");
    assert!(texts.iter().any(|text| text.contains("Edit")));
    assert!(texts.iter().all(|text| crate::text::width(text) <= 20));
    let next = find_next_line(&lines, 1, 1, |line| line.kind == LineKind::You);
    assert_eq!(next, Some(0));
}

#[test]
fn short_code_lines_keep_their_indent() {
    let mut lines = Vec::new();
    wrap_into(&mut lines, LineKind::Text, "fn a() {\n    b();\n}", 40);
    assert_eq!(lines[1].text, "    b();");
}

#[test]
fn a_diff_colors_added_and_removed_lines() {
    let diff = "diff --git a/x b/x\nindex 1..2\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n same";
    let kinds: Vec<LineKind> = build_change_lines("notes.txt\n", diff, 80)
        .iter()
        .map(|line| line.kind)
        .collect();
    assert_eq!(kinds[..2], [LineKind::You, LineKind::Added]);
    assert_eq!(
        kinds[kinds.len() - 3..],
        [LineKind::Removed, LineKind::Added, LineKind::Text]
    );
}

#[test]
fn a_message_goes_only_into_an_empty_box() {
    assert!(is_message_box_empty(&rows(&[
        "❯ hello",
        "● done",
        "────",
        "❯",
        "────"
    ])));
    assert!(!is_message_box_empty(&rows(&["────", "❯ half written"])));
    assert!(!is_message_box_empty(&rows(&[
        "Do you want this?",
        "❯ 1. Yes"
    ])));
    assert!(!is_message_box_empty(&rows(&["nothing here"])));
    assert!(has_typed_text(
        &rows(&["❯ please add a test for the login page"]),
        "please add a test for the login page"
    ));
    assert!(!has_typed_text(&rows(&["please add"]), "please add"));
}

#[test]
fn project_folders_follow_the_home_folder() {
    let home = Path::new("/home/sam");
    let expected = home.join("code").join("app");
    assert_eq!(
        guess_folder("C:\\Users\\Sam\\code\\app", "C:\\Users\\Sam", home),
        expected.to_string_lossy()
    );
    assert_eq!(
        guess_folder("D:\\work\\app", "C:\\Users\\Sam", home),
        "D:\\work\\app"
    );
}

#[test]
fn unpack_choices_say_what_happens() {
    let item = |change, runs_programs| UnpackItem {
        name: "x".to_string(),
        change,
        target: "x".into(),
        runs_programs,
    };
    let note = |item: &UnpackItem, is_taken| describe_item(item, is_taken).note;
    assert_eq!(
        note(&item(Change::Added, true), false),
        "runs programs, left out"
    );
    assert_eq!(
        note(&item(Change::Changed, false), false),
        "different, keep mine"
    );
    assert_eq!(
        note(&item(Change::Changed, false), true),
        "take the one in the file"
    );
}

#[test]
fn undo_rows_show_what_changed_after_each_message() {
    let snapshot = |label: &str, changed_files, is_dropped| Snapshot {
        id: label.to_string(),
        tree: String::new(),
        at_ms: 0,
        chat_id: String::new(),
        label: label.to_string(),
        is_dropped,
        changed_files,
    };
    let entries = list_snapshot_entries(
        &[
            snapshot("newest", 1, false),
            snapshot("lost", 0, true),
            snapshot("oldest", 0, false),
        ],
        60_000,
    );
    assert!(entries[1].note.starts_with("no copy"));
    assert_eq!(entries[0].label, "newest");
    assert!(!entries[0].note.contains("changed"));
}

#[test]
fn pack_files_are_named_after_what_is_inside() {
    let day = jiff::civil::date(2026, 12, 22);
    assert_eq!(
        build_pack_name(&PackWhat::Setup, day),
        "claude-setup-2026-12-22"
    );
    assert_eq!(
        build_pack_name(&PackWhat::Everything, day),
        "claude-everything-2026-12-22"
    );
}
