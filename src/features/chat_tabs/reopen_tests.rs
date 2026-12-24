use super::*;

fn chat(chat_id: Option<&str>, background_id: Option<&str>) -> SavedChat {
    SavedChat {
        folder: "/work".to_string(),
        chat_id: chat_id.map(str::to_string),
        background_id: background_id.map(str::to_string),
        is_side_by_side: false,
    }
}

#[test]
fn saved_chats_come_back_once() {
    let launcher = tempfile::tempdir().unwrap();
    assert!(!is_restarting(launcher.path()));
    let chats = vec![chat(Some("a"), None), chat(None, None)];
    save_chats(launcher.path(), &chats).unwrap();
    assert!(is_restarting(launcher.path()));
    assert_eq!(take_saved_chats(launcher.path()), chats);
    assert!(!is_restarting(launcher.path()));
    assert_eq!(take_saved_chats(launcher.path()), []);
}

#[test]
fn old_saved_chats_are_dropped() {
    let launcher = tempfile::tempdir().unwrap();
    save_chats(launcher.path(), &[chat(Some("a"), None)]).unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(600);
    fs::File::options()
        .write(true)
        .open(find_saved_file(launcher.path()))
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_eq!(take_saved_chats(launcher.path()), []);
    assert!(!find_saved_file(launcher.path()).exists());
}

#[test]
fn each_chat_opens_the_way_it_was_open() {
    let dir = "/work".to_string();
    let id = "a".to_string();
    assert_eq!(
        chat(Some("a"), None).to_outcome(),
        Outcome::Resume {
            dir: dir.clone(),
            id: id.clone()
        }
    );
    assert_eq!(
        chat(Some("a"), Some("b1")).to_outcome(),
        Outcome::Attach {
            dir: dir.clone(),
            id,
            background_id: "b1".to_string()
        }
    );
    assert_eq!(chat(None, None).to_outcome(), Outcome::NewChat { dir });
}
