use std::collections::BTreeSet;
use std::path::Path;

use super::answer::{has_typed_text, is_message_box_empty};
use super::changes::build_change_lines;
use super::list_screen::{ListEntry, ListScreen, place_list, step_selection};
use super::menu::ToolsEnd;
use super::pack_screen::build_pack_name;
use super::profile_screen::{build_screen, parse_percent};
use super::reader_screen::build_chat_lines;
use super::saved_menu::{SavedStep, build_saved_menu, describe_saved_step};
use super::skills_screen::{build_shelf_screen, list_shelves};
use super::text_view::{LineKind, find_next_line, wrap_into};
use super::undo_screen::{ask_to_go_back, list_snapshot_entries};
use super::unpack_screen::{describe_choice, find_newest_pack, group_choices, guess_folder};
use crate::account::sign_in::parse_sign_in;
use crate::chats::Chat;
use crate::pack::{Change, PackWhat, UnpackItem};
use crate::profiles::{AtLimit, Profile, Profiles};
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
    let entries = (0..60).map(|number| ListEntry::new(format!("entry {number}"), "note"));
    let screen = ListScreen {
        keys: vec![('o', "turn off")],
        ..ListScreen::new("Tools", vec!["pick one".to_string()], entries.collect())
    };
    let painter = Painter::new(ColorMode::Palette16, true);
    let place = |selected| {
        let placed = place_list(
            &screen,
            "Chat › Tools",
            selected,
            (80, 24),
            &Colors::default(),
            &painter,
        );
        placed.rows.join("\n")
    };
    let first = place(0);
    for expected in ["pick one", "Tools", " Enter ", " O ", "turn off", " Esc "] {
        assert!(first.contains(expected), "{expected}: {first}");
    }
    assert!(first.contains("more below"), "{first}");
    let last = place(59);
    assert!(last.contains("entry 59"));
    assert!(!last.contains("entry 1 "));
    assert!(!last.contains("more below"));
}

#[test]
fn a_chat_reads_as_names_text_and_folded_steps() {
    let mut answer = message(Role::Claude, "a long answer that needs two lines");
    let tool = |name: &str, target: &str| ToolUse {
        name: name.to_string(),
        target: Some(target.to_string()),
    };
    answer.tools = vec![tool("Edit", "src/login.rs"), tool("Bash", "npm test")];
    let mut quiet = message(Role::Claude, "");
    quiet.tools = vec![tool("Edit", "src/login.rs"), tool("Write", "a.md")];
    let messages = [message(Role::You, "hi"), answer, quiet];
    let read = |shows_files| -> Vec<String> {
        let lines = build_chat_lines(&messages, 40, shows_files);
        lines.into_iter().map(|line| line.text).collect()
    };
    let folded = [
        "You",
        "hi",
        "",
        "Claude",
        "a long answer that needs two lines",
        "› changed 2 files, 1 other step",
        "",
    ];
    assert_eq!(read(false), folded);
    let open = read(true);
    assert_eq!(open.len(), folded.len() + 4);
    assert!(open.contains(&"  Bash npm test".to_string()), "{open:?}");
    let narrow = build_chat_lines(&messages, 20, true);
    assert!(
        narrow
            .iter()
            .all(|line| crate::text::width(&line.text) <= 20)
    );
}

#[test]
fn answers_lose_their_markup() {
    let answer = "## Plan\n**Two** steps\n\n```ts\nlet a = 1;\n```\n#1 is done";
    let lines = build_chat_lines(&[message(Role::Claude, answer)], 40, false);
    let shown: Vec<(LineKind, &str)> = lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            (LineKind::Claude, "Claude"),
            (LineKind::Heading, "Plan"),
            (LineKind::Text, "Two steps"),
            (LineKind::Text, ""),
            (LineKind::Code, "  let a = 1;"),
            (LineKind::Text, "#1 is done"),
            (LineKind::Text, ""),
        ]
    );
}

#[test]
fn jumping_between_messages_stops_at_both_ends() {
    let messages = [
        message(Role::You, "first"),
        message(Role::Claude, "answer"),
        message(Role::You, "second"),
    ];
    let lines = build_chat_lines(&messages, 80, false);
    let jump = |from, step| find_next_line(&lines, from, step, |line| line.kind == LineKind::You);
    assert_eq!(jump(0, 1), Some(6));
    assert_eq!(jump(6, -1), Some(0));
    assert_eq!(jump(0, -1), None);
    assert_eq!(jump(6, 1), None);
    assert_eq!(find_next_line(&[], 0, 1, |_| true), None);
}

#[test]
fn short_code_lines_keep_their_indent() {
    let mut lines = Vec::new();
    wrap_into(&mut lines, LineKind::Text, "fn a() {\n    b();\n}", 40);
    assert_eq!(lines[1].text, "    b();");
}

#[test]
fn a_diff_colors_added_and_removed_lines() {
    let diff = "diff --git a/my page.txt b/my page.txt\nindex 1..2\n--- a/x\n+++ b/x\n@@ -1 +7,2 @@ fn x\n--- old\n+new\n\\ No newline at end of file\n same";
    let lines = build_change_lines("", diff, 80);
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(
        texts,
        ["my page.txt", "around line 7", "--- old", "+new", " same"]
    );
    let kinds: Vec<LineKind> = build_change_lines("notes.txt\n", diff, 80)
        .iter()
        .map(|line| line.kind)
        .collect();
    assert_eq!(kinds[..2], [LineKind::File, LineKind::Added]);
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
    assert!(!has_typed_text(&rows(&["❯ 1. Yes"]), "1"));
    assert!(has_typed_text(&rows(&["❯ 1"]), "1"));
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
fn unpack_asks_once_per_skill_and_for_everything_that_differs() {
    let item = |name: &str, change, runs_programs| UnpackItem {
        name: name.to_string(),
        change,
        target: "x".into(),
        runs_programs,
    };
    let choices = group_choices(&[
        item("claude/skills/deploy/SKILL.md", Change::Added, true),
        item("claude/skills/deploy/run.sh", Change::Added, true),
        item("claude/CLAUDE.md", Change::Same, true),
        item("settings.json, theme", Change::Changed, false),
        item("settings.json, model", Change::Added, false),
    ]);
    let labels: Vec<&str> = choices.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!(labels, ["skill deploy", "settings.json, theme"]);
    assert_eq!(choices[0].names.len(), 2);
    let mut taken = BTreeSet::new();
    assert_eq!(describe_choice(&choices[0], &taken).note, "leave out");
    assert_eq!(
        describe_choice(&choices[1], &taken).note,
        "you have another version, keep mine"
    );
    taken.extend(choices[0].names.clone());
    assert_eq!(describe_choice(&choices[0], &taken).note, "bring in");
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
    assert_eq!(ask_to_go_back("fix it"), "Go back to before \"fix it\"?");
    assert_eq!(ask_to_go_back("your undo"), "Go back to before your undo?");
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

#[test]
fn after_a_save_the_menu_names_the_file_and_every_choice_ends_in_a_popup() {
    let file = std::path::Path::new("Documents").join("Recipe import.md");
    let menu = build_saved_menu(&file);
    assert_eq!(menu.entries.len(), 4);
    assert!(menu.intro[1].ends_with("Recipe import.md"));
    let say = |step, result| describe_saved_step(step, &file, result);
    let shown = |end| match end {
        ToolsEnd::Notice(text) | ToolsEnd::Problem(text) => text,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        shown(say(SavedStep::Leave, Ok(()))),
        "Saved as Recipe import.md in Documents"
    );
    assert_eq!(
        shown(say(SavedStep::Open, Ok(()))),
        "Opening Recipe import.md"
    );
    assert!(shown(say(SavedStep::Copy, Ok(()))).contains("copied"));
    assert!(shown(say(SavedStep::ShowFolder, Ok(()))).contains("folder"));
    let failed = shown(say(
        SavedStep::Copy,
        Err("no clipboard program found".to_string()),
    ));
    assert!(failed.contains("found. The chat is saved as Recipe import.md in Documents"));
}

#[test]
fn unpack_offers_the_newest_pack_and_skips_other_files() {
    let folder = tempfile::tempdir().unwrap();
    let (documents, downloads) = (folder.path().join("a"), folder.path().join("b"));
    let folders = [
        documents.clone(),
        downloads.clone(),
        folder.path().join("missing"),
    ];
    std::fs::create_dir_all(&documents).unwrap();
    std::fs::create_dir_all(downloads.join("claude-folder.tar.gz")).unwrap();
    assert_eq!(find_newest_pack(&folders), None);
    let write = |file: &std::path::Path, age_s: u64| {
        let made = std::fs::File::create(file).unwrap();
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(age_s);
        made.set_modified(at).unwrap();
    };
    let newest = downloads.join("claude-setup-2026-12-23.tar.gz");
    write(&documents.join("claude-chat-2026-12-20.tar.gz"), 500);
    write(&newest, 100);
    write(&documents.join("photos.tar.gz"), 1);
    assert_eq!(find_newest_pack(&folders), Some(newest));
}

#[test]
fn the_skill_page_shows_ours_first_and_finds_by_any_word() {
    let claude = tempfile::tempdir().unwrap();
    let folder = claude.path().join("skills").join("deploy");
    std::fs::create_dir_all(&folder).unwrap();
    let text = "---\ndescription: Puts the site online\n---\n";
    std::fs::write(folder.join("SKILL.md"), text).unwrap();
    let labels = |words: &str| -> Vec<String> {
        let shelves = list_shelves(claude.path(), None, words);
        let entries = build_shelf_screen(&shelves, words).entries;
        entries.into_iter().map(|entry| entry.label).collect()
    };
    let all = [
        "FROM CLAUDE LAUNCHER",
        "ccl:create-ccl-skin",
        "ccl:search-chats",
        "ccl:switch-accounts",
        "YOURS",
        "deploy",
    ];
    assert_eq!(labels(""), all);
    assert_eq!(labels("ONLINE site"), ["YOURS", "deploy"]);
    assert!(labels("nothing like it").is_empty());
}

#[test]
fn the_accounts_page_starts_with_main_and_says_who_is_signed_in() {
    let profile = |name: &str| Profile {
        name: name.to_string(),
        dir: std::path::PathBuf::from(name),
    };
    let accounts = [
        (
            profile("Main"),
            parse_sign_in(br#"{"loggedIn":true,"email":"a@x.com"}"#),
        ),
        (
            profile("Work"),
            parse_sign_in(br#"{"loggedIn":false,"apiProvider":"firstParty"}"#),
        ),
    ];
    let profiles = Profiles::default();
    let screen = build_screen(&profiles, &accounts, Path::new("Main"), None);
    let rows: Vec<(&str, &str)> = screen
        .entries
        .iter()
        .map(|entry| (entry.label.as_str(), entry.note.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("Main", "open now   a@x.com"),
            ("Work", "not signed in, Enter signs in"),
            ("Add an account", "sign in with another Claude account"),
            ("Auto switch", "off"),
            ("Limit message", "on, you decide"),
            ("  7 day limit", "full at 99%"),
            ("  5 hour limit", "full at 99%"),
        ]
    );
    let quiet = Profiles {
        at_limit: AtLimit::Stay,
        ..Profiles::default()
    };
    let screen = build_screen(&quiet, &accounts, Path::new("Main"), None);
    assert_eq!(screen.entries.len(), 5);
    let automatic = Profiles {
        at_limit: AtLimit::Switch,
        ..Profiles::default()
    };
    let screen = build_screen(&automatic, &accounts, Path::new("Main"), None);
    let labels: Vec<&str> = screen.entries[3..]
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(labels, ["Auto switch", "  7 day limit", "  5 hour limit"]);
    assert!(screen.entries[3].note.starts_with("on, "));
    let alone = build_screen(&profiles, &accounts[..1], Path::new("Main"), None);
    assert_eq!(alone.entries.len(), 2);
}

#[test]
fn a_percentage_is_any_number_from_0_to_100() {
    let table = [
        ("99", Some(99)),
        (" 80 % ", Some(80)),
        ("0", Some(0)),
        ("100", Some(100)),
        ("101", None),
        ("-1", None),
        ("half", None),
        ("", None),
    ];
    for (typed, expected) in table {
        assert_eq!(parse_percent(typed), expected, "{typed}");
    }
}

#[test]
fn the_accounts_page_says_what_f_does_for_the_named_folder() {
    let account = |name: &str, status: &[u8]| {
        let profile = Profile {
            name: name.to_string(),
            dir: std::path::PathBuf::from(name),
        };
        (profile, parse_sign_in(status))
    };
    let accounts = [
        account("Main", br#"{"loggedIn":true,"email":"a@x.com"}"#),
        account("Work", br#"{"loggedIn":false,"apiProvider":"firstParty"}"#),
    ];
    let chat = Chat {
        dir: "/code/shop".to_string(),
        ..Chat::default()
    };
    let describe = |rule: Option<(&str, &str)>| {
        let mut profiles = Profiles::default();
        if let Some((folder, name)) = rule {
            profiles.set_folder_rule(Path::new(folder), Some(name));
        }
        build_screen(&profiles, &accounts, Path::new("Main"), Some(&chat))
    };
    let table = [
        (
            None,
            "New chats in shop use the account that is open. Press F on an account to always use it there.",
        ),
        (
            Some(("/code/shop", "Main")),
            "New chats in shop always use Main. Press F on Main to stop that.",
        ),
        (
            Some(("/code/shop", "Work")),
            "New chats in shop always use Work, which is not signed in. Press F on Work to stop that.",
        ),
        (
            Some(("/code", "Main")),
            "New chats in shop always use Main. Press F on another account to use that one.",
        ),
    ];
    for (rule, expected) in table {
        assert_eq!(describe(rule).intro[1], expected);
    }
    let painter = Painter::new(ColorMode::Palette16, true);
    let screen = describe(None);
    let placed = place_list(
        &screen,
        "Accounts",
        0,
        (80, 24),
        &Colors::default(),
        &painter,
    );
    let shown = placed.rows.join("\n");
    for expected in [
        "set main",
        "rename",
        "always use here",
        "sign in",
        "remove",
        "back",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
}
