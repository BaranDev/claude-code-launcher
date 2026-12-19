use std::path::Path;

use crossterm::event::KeyCode;

use super::folders::FolderRow;
use super::tests::{chat, key, open_picker};
use super::*;

const UNSAFE_DIRS: [&str; 3] = ["/tmp/a\tb", "/tmp/a\nb", "/tmp/a\r\nb"];

fn assert_rejected(picker: &Picker, action: Action) {
    assert_eq!(action, Action::Redraw);
    let message = picker.message.clone().unwrap();
    assert!(
        message.starts_with("folder name has a tab or line break: /tmp/a"),
        "{message}"
    );
    assert!(!message.contains(['\t', '\r', '\n']), "{message:?}");
}

#[test]
fn resume_refuses_a_dir_with_a_tab_or_line_break() {
    let layout = layout_for(120, 40, false);
    for dir in UNSAFE_DIRS {
        let chats = vec![chat("one", dir, &["hello"])];
        let mut picker = open_picker(&chats);
        let action = picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
        assert_rejected(&picker, action);
    }
}

#[test]
fn folders_view_refuses_a_dir_with_a_tab_or_line_break() {
    let layout = layout_for(120, 40, true);
    for dir in UNSAFE_DIRS {
        let mut picker = open_picker(&[]);
        picker.is_folder_view = true;
        picker.folders.rows = vec![FolderRow {
            dir: dir.to_string(),
            chats: 1,
            last_ms: None,
        }];
        picker.selected = 0;
        let action = picker.handle(key(KeyCode::Enter), &[], &layout, Path::new("/"));
        assert_rejected(&picker, action);
    }
}

#[test]
fn new_chat_and_create_folder_refuse_a_dir_with_a_tab_or_line_break() {
    for dir in UNSAFE_DIRS {
        let mut picker = open_picker(&[]);
        let action = picker.start_chat_in(dir.to_string());
        assert_rejected(&picker, action);
        assert!(!picker.is_confirming_create());
    }
}

#[test]
fn a_clean_dir_still_starts_a_chat() {
    let mut picker = open_picker(&[]);
    assert_eq!(
        picker.start_chat_in("/tmp/ok".to_string()),
        Action::Done(Outcome::NewChat {
            dir: "/tmp/ok".to_string()
        })
    );
}

#[cfg(unix)]
#[test]
fn typed_existing_and_created_dirs_with_a_tab_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout_for(120, 40, false);
    let existing = root.path().join("has\ttab");
    std::fs::create_dir_all(&existing).unwrap();
    let mut picker = open_picker(&[]);
    super::tests::type_text(&mut picker, &existing.to_string_lossy(), &[], &layout);
    let action = picker.handle(key(KeyCode::Enter), &[], &layout, root.path());
    assert_eq!(action, Action::Redraw);
    assert!(
        picker
            .message
            .clone()
            .unwrap()
            .contains("tab or line break")
    );

    let missing = root.path().join("new\nline");
    let mut picker = open_picker(&[]);
    super::tests::type_text(&mut picker, &missing.to_string_lossy(), &[], &layout);
    let action = picker.handle(key(KeyCode::Enter), &[], &layout, root.path());
    assert_eq!(action, Action::Redraw);
    assert!(
        picker
            .message
            .clone()
            .unwrap()
            .contains("tab or line break")
    );
    assert!(!picker.is_confirming_create());
    assert!(!missing.exists());
}
