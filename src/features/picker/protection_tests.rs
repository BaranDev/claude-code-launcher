use std::fs;
use std::path::Path;

use crossterm::event::KeyCode;

use super::organize_keys::load_organization;
use super::tests::{chat, chats_in, ctrl, key, open_picker, screen_text, type_text};
use super::{Action, Outcome, Picker, layout_for};
use crate::chats::Chat;
use crate::chats::index::load_deleted_chats;
use crate::chats::moved::follow_moved_folders;
use crate::organize::Organization;

fn stored_chat(claude_dir: &Path, title: &str, folder: &Path) -> Chat {
    let project = claude_dir.join("projects").join("demo");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(folder).unwrap();
    let mut item = chat(title, &folder.to_string_lossy(), &["hello"]);
    item.id = format!("id-{title}");
    item.transcript = project.join(format!("{}.jsonl", item.id));
    fs::write(&item.transcript, "{}\n").unwrap();
    item
}

fn picker_in(launcher_dir: &Path, chats: &[Chat]) -> Picker {
    let mut picker = open_picker(chats);
    picker.launcher_dir = launcher_dir.to_path_buf();
    picker
}

#[test]
fn ctrl_x_asks_first_and_any_other_key_keeps_the_chat() {
    let root = tempfile::tempdir().unwrap();
    let chats = vec![stored_chat(root.path(), "one", &root.path().join("work"))];
    let layout = layout_for(120, 40, true);
    for code in [KeyCode::Esc, KeyCode::Char('y')] {
        let mut picker = picker_in(&root.path().join("launcher"), &chats);
        picker.handle(ctrl('x'), &chats, &layout, root.path());
        assert!(picker.is_confirming_delete());
        assert!(
            picker
                .message
                .as_deref()
                .unwrap()
                .contains("Delete this chat?")
        );
        picker.handle(key(code), &chats, &layout, root.path());
        assert!(!picker.is_confirming_delete());
        assert_eq!(picker.message, None);
        assert!(chats[0].transcript.is_file());
    }
}

#[test]
fn a_deleted_chat_leaves_the_list_and_comes_back_when_restored() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let work = root.path().join("work");
    let mut chats = vec![
        stored_chat(root.path(), "one", &work),
        stored_chat(root.path(), "two", &work),
    ];
    let transcript = chats[0].transcript.clone();
    let mut picker = picker_in(&launcher, &chats);
    picker.delete_unless_open(0, &chats, |_, _| false);
    assert!(picker.apply_removed_chat(&mut chats));
    assert_eq!(chats.len(), 1);
    assert_eq!(picker.hits.len(), 1);
    assert!(!transcript.exists());

    let mut deleted = load_deleted_chats(root.path(), &launcher.join("cache"), &launcher);
    assert_eq!(deleted.len(), 1);
    assert!(deleted[0].is_in_trash);
    let mut view = Picker::new();
    view.launcher_dir = launcher;
    view.show_deleted(&deleted);
    assert!(view.is_selected_restorable());
    assert!(screen_text(&view, &deleted, 140, 40).contains("can be restored"));
    view.choose_deleted_chat(&deleted);
    assert!(view.apply_removed_chat(&mut deleted));
    assert!(transcript.is_file());
    assert!(deleted.is_empty());
}

#[test]
fn an_open_chat_is_not_deleted() {
    let root = tempfile::tempdir().unwrap();
    let mut chats = vec![stored_chat(root.path(), "one", &root.path().join("work"))];
    let mut picker = picker_in(&root.path().join("launcher"), &chats);
    picker.delete_unless_open(0, &chats, |_, _| true);
    assert!(!picker.apply_removed_chat(&mut chats));
    assert!(chats[0].transcript.is_file());
    assert_eq!(
        picker.message.as_deref(),
        Some("this chat is open, close it first")
    );
}

#[test]
fn a_lost_chat_starts_a_new_chat_in_its_folder() {
    let root = tempfile::tempdir().unwrap();
    let mut lost = chats_in(root.path(), &["work"]);
    lost[0].is_gone = true;
    let mut view = Picker::new();
    view.show_deleted(&lost);
    assert!(!view.is_selected_restorable());
    assert_eq!(
        view.choose_deleted_chat(&lost),
        Action::Done(Outcome::NewChat {
            dir: lost[0].dir.clone()
        })
    );
}

#[test]
fn a_moved_folder_is_asked_once_and_remembered() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let old = root.path().join("old").to_string_lossy().into_owned();
    let new = root.path().join("new");
    fs::create_dir_all(&new).unwrap();
    let mut chats = vec![chat("Moved", &old, &["hi"])];
    let layout = layout_for(120, 40, true);
    let mut picker = picker_in(&launcher, &chats);
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(picker.rename_label(), Some(" NEW FOLDER "));
    assert_eq!(picker.edited_text().0, old);

    let wrong = picker.open_in_new_folder(0, &old, &chats);
    assert_eq!(wrong, Action::Redraw);
    assert!(picker.is_renaming());

    let action = picker.open_in_new_folder(0, &new.to_string_lossy(), &chats);
    let Action::Done(Outcome::Resume { dir, id }) = action else {
        panic!("{action:?}");
    };
    assert_eq!(id, chats[0].id);
    assert!(Path::new(&dir).is_dir());
    follow_moved_folders(&mut chats, &launcher);
    assert_eq!(chats[0].dir, dir);
}

#[test]
fn a_chat_close_to_auto_deletion_says_so_in_its_row() {
    let mut chats = vec![chat("Soon", "/work/alpha", &["hi"])];
    chats[0].days_left = Some(5);
    let picker = open_picker(&chats);
    assert!(screen_text(&picker, &chats, 160, 40).contains("Gets auto-deleted in 5 days"));
}

#[test]
fn a_continued_chat_keeps_its_star_and_group() {
    let root = tempfile::tempdir().unwrap();
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("old");
    organization.move_to_group(&["old".to_string(), "other".to_string()], "auth");
    organization.save(root.path()).unwrap();
    let mut chats = vec![
        chat("Continued", "/work", &["hi"]),
        chat("Other", "/work", &["hi"]),
    ];
    chats[0].id = "new".to_string();
    chats[0].previous_ids = vec!["old".to_string()];
    chats[1].id = "other".to_string();
    let loaded = load_organization(root.path(), &chats);
    assert!(loaded.favorite_chats.contains("new"));
    assert_eq!(loaded.groups[0].members, ["new", "other"]);
}

#[test]
fn typing_still_works_after_a_delete_was_cancelled() {
    let root = tempfile::tempdir().unwrap();
    let chats = vec![stored_chat(root.path(), "one", &root.path().join("work"))];
    let layout = layout_for(120, 40, true);
    let mut picker = picker_in(&root.path().join("launcher"), &chats);
    picker.handle(ctrl('x'), &chats, &layout, root.path());
    picker.handle(key(KeyCode::Esc), &chats, &layout, root.path());
    type_text(&mut picker, "one", &chats, &layout);
    assert!(picker.query.ends_with("one"));
}

#[test]
fn a_deleted_chat_keeps_its_star_and_group_until_it_is_restored() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let work = root.path().join("work");
    let mut chats = vec![
        stored_chat(root.path(), "one", &work),
        stored_chat(root.path(), "two", &work),
    ];
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("id-one");
    organization.move_to_group(&["id-one".to_string(), "id-two".to_string()], "auth");
    organization.save(&launcher).unwrap();
    let mut picker = picker_in(&launcher, &chats);
    picker.delete_unless_open(0, &chats, |_, _| false);
    picker.apply_removed_chat(&mut chats);

    let loaded = load_organization(&launcher, &chats);
    assert!(loaded.favorite_chats.contains("id-one"));
    assert_eq!(loaded.groups[0].members, ["id-one", "id-two"]);
    let mut reopened = Picker::new();
    reopened.organization = loaded;
    reopened.update_hits(&chats);
    let text = screen_text(&reopened, &chats, 140, 40);
    assert!(text.contains("auth  1 chat"), "{text}");
}
