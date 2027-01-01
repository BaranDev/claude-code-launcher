use super::super::host_tests::open_host;
use super::super::sessions::ClaudeSession;
use super::*;
use crate::features::tab_status::hook::TabState;

fn saved(chat_id: &str, side_place: Option<usize>) -> SavedChat {
    SavedChat {
        folder: "/work".to_string(),
        chat_id: Some(chat_id.to_string()),
        background_id: None,
        is_side_by_side: side_place.is_some(),
        side_place: side_place.unwrap_or(0),
    }
}

fn chat(id: &str, folder: &Path) -> Chat {
    Chat {
        id: id.to_string(),
        title: format!("chat {id}"),
        dir: folder.to_string_lossy().into_owned(),
        ..Chat::default()
    }
}

fn list_ids(host: &TabHost) -> Vec<u64> {
    host.tabs.iter().map(|tab| tab.id).collect()
}

fn session(id: &str, process_id: Option<u32>, background_id: Option<&str>) -> ClaudeSession {
    ClaudeSession {
        session_id: id.to_string(),
        process_id,
        background_id: background_id.map(str::to_string),
        status: "idle".to_string(),
        folder: None,
        name: None,
        account_dir: std::path::PathBuf::new(),
    }
}

#[test]
fn a_saved_set_holds_the_order_and_the_sides_of_the_open_tabs() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 4);
    host.merged = vec![4, 2];
    host.tabs[2].start.kind = TabKind::Attached;
    host.tabs[2].start.background_id = Some("b3".to_string());
    let set = host.list_for_set().unwrap();
    let places: Vec<(&str, bool, usize)> = set
        .iter()
        .map(|chat| {
            let id = chat.chat_id.as_deref().unwrap();
            (id, chat.is_side_by_side, chat.side_place)
        })
        .collect();
    let wanted = [
        ("1", false, 0),
        ("2", true, 1),
        ("3", false, 0),
        ("4", true, 0),
    ];
    assert_eq!(places, wanted);
    assert!(set.iter().all(|chat| chat.background_id.is_none()));
}

#[test]
fn a_new_chat_with_nothing_typed_is_saved_as_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let host = open_host(folder.path(), 1);
    host.tabs[0].live().has_report = true;
    let set = host.list_for_set().unwrap();
    assert_eq!(set[0].chat_id, None);
    assert_eq!(set[0].folder, folder.path().to_string_lossy());
}

#[test]
fn a_cleared_chat_is_saved_as_its_folder_and_a_used_one_is_not() {
    let claude = tempfile::tempdir().unwrap();
    let launcher = claude.path().join("launcher");
    let project = claude.path().join("projects").join("demo");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&launcher).unwrap();
    let cleared = r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#;
    let used = r#"{"type":"user","message":{"content":"fix the login"}}"#;
    std::fs::write(project.join("1.jsonl"), cleared).unwrap();
    std::fs::write(project.join("2.jsonl"), [cleared, used].join("\n")).unwrap();
    std::fs::write(project.join("3.jsonl"), cleared).unwrap();
    let host = open_host(&launcher, 4);
    for (tab, state) in host.tabs.iter().zip([
        TabState::YourTurn,
        TabState::YourTurn,
        TabState::Working,
        TabState::YourTurn,
    ]) {
        let mut live = tab.live();
        live.has_report = true;
        live.has_messages = true;
        live.state = state;
    }
    let ids: Vec<Option<String>> = host
        .list_for_set()
        .unwrap()
        .into_iter()
        .map(|chat| chat.chat_id)
        .collect();
    let kept = |id: &str| Some(id.to_string());
    assert_eq!(ids, [None, kept("2"), kept("3"), kept("4")]);
}

#[test]
fn a_chat_claude_did_not_name_yet_stops_the_save() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 2);
    host.tabs[1].start.chat_id = None;
    let reason = host.list_for_set().unwrap_err();
    assert!(reason.contains("which chat chat 2 is"), "{reason}");
}

#[test]
fn chats_that_are_open_already_are_used_again_in_the_saved_order() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 4);
    host.lookup.remember(Some(Vec::new()));
    host.tabs[0].live().enter_state(TabState::Working);
    let chats: Vec<Chat> = ["1", "2", "3", "4"]
        .map(|id| chat(id, folder.path()))
        .to_vec();
    let wanted = [saved("3", Some(1)), saved("1", Some(0))];
    assert!(host.open_set_chats(&wanted, &chats));
    assert_eq!(list_ids(&host), [2, 4, 3, 1]);
    assert_eq!(host.merged, [1, 3]);
    assert_eq!(host.selected, Some(3));
    assert_eq!(host.next_popup, None);
    assert_eq!(host.find(1).unwrap().live().state, TabState::Working);
}

#[test]
fn a_set_without_sides_leaves_the_open_ones_together() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 3);
    host.merged = vec![2, 3];
    host.lookup.remember(Some(Vec::new()));
    let chats = [chat("1", folder.path())];
    assert!(host.open_set_chats(&[saved("1", None)], &chats));
    assert_eq!(host.merged, [2, 3]);
    assert_eq!(list_ids(&host), [2, 3, 1]);
}

#[test]
fn an_empty_open_chat_is_used_again_once() {
    let folder = tempfile::tempdir().unwrap();
    let host = open_host(folder.path(), 1);
    host.tabs[0].live().has_report = true;
    let here = folder.path().to_string_lossy().into_owned();
    assert_eq!(host.find_empty_tab_in(&here, &[]), Some(1));
    let taken = [(1, saved("1", None))];
    assert_eq!(host.find_empty_tab_in(&here, &taken), None);
    assert_eq!(host.find_empty_tab_in("/elsewhere", &[]), None);
}

#[test]
fn a_chat_that_cannot_open_is_skipped_and_named() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 1);
    host.lookup.remember(Some(vec![
        session("other", Some(77), None),
        session("behind", Some(78), Some("b1")),
    ]));
    let chats = [
        chat("1", folder.path()),
        chat("other", folder.path()),
        chat("moved", &folder.path().join("nowhere")),
    ];
    let skip = |id: &str| host.pick_way_to_open(&saved(id, None), &chats, &[]);
    let reason = |id: &str| skip(id).err().map(|skipped| skipped.reason);
    assert_eq!(reason("other"), Some(SkipReason::OtherWindow));
    assert_eq!(reason("moved"), Some(SkipReason::NoFolder));
    assert_eq!(reason("nobody"), Some(SkipReason::Gone));
    assert_eq!(reason("1"), None);
    let behind = ["behind".to_string()];
    let behind: Vec<&String> = behind.iter().collect();
    assert!(!host.lookup.is_in_other_window(&behind));
    assert!(host.lookup.find_background(&behind).is_some());
    let wanted = ["1", "other", "nobody"].map(|id| saved(id, None));
    assert!(host.open_set_chats(&wanted, &chats));
    let popup = host.next_popup.take().unwrap();
    assert_eq!(popup.title, "2 chats did not open");
    assert_eq!(
        popup.text,
        "Chat other is open in another window. A chat is no longer here."
    );
    assert!(!host.open_set_chats(&[saved("nobody", None)], &chats));
}

#[test]
fn a_chat_that_got_a_new_id_is_still_found() {
    let folder = tempfile::tempdir().unwrap();
    let renewed = Chat {
        previous_ids: vec!["old".to_string()],
        ..chat("new", folder.path())
    };
    let chats = [chat("1", folder.path()), renewed];
    let found = find_saved_chat(&chats, &saved("old", None)).unwrap();
    assert_eq!(found.id, "new");
}

#[test]
fn many_skipped_chats_are_counted_not_listed() {
    let skipped = ["a", "b", "c"].map(|name| Skipped {
        name: name.to_string(),
        reason: SkipReason::Gone,
    });
    let popup = describe_skipped(&skipped).unwrap();
    assert_eq!(popup.title, "3 chats did not open");
    assert_eq!(popup.text, "3 chats are no longer here.");
    assert_eq!(describe_skipped(&[]), None);
}

#[test]
fn nothing_opens_while_claude_does_not_say_what_runs() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 2);
    let chats = [chat("1", folder.path())];
    assert!(!host.open_set_chats(&[saved("1", None)], &chats));
    let popup = host.next_popup.take().unwrap();
    assert!(popup.text.contains("Try again in a moment"));
    assert_eq!(list_ids(&host), [1, 2]);
}
