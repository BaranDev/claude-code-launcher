use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;

use super::organize_keys::load_organization;
use super::render::is_list_sliding;
use super::tests::{chat, chats_in, ctrl, key, open_picker, screen_text, truecolor, type_text};
use super::{Action, Outcome, Picker, layout_for};
use crate::chats::Chat;
use crate::chats::index::load_deleted_chats;
use crate::chats::moved::follow_moved_folders;
use crate::organize::Organization;
use crate::skin::builtin_skin;
use crate::term::input::Input;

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
fn a_question_ends_when_another_message_takes_its_place() {
    let root = tempfile::tempdir().unwrap();
    let chats = vec![stored_chat(root.path(), "one", &root.path().join("work"))];
    let layout = layout_for(120, 40, true);
    let mut picker = picker_in(&root.path().join("launcher"), &chats);
    picker.handle(ctrl('x'), &chats, &layout, root.path());
    picker.show_notice("closed");
    assert!(!picker.is_confirming_delete());
    picker.handle(ctrl('x'), &chats, &layout, root.path());
    assert!(picker.drop_questions());
    assert_eq!(picker.message, None);
    picker.handle(ctrl('r'), &chats, &layout, root.path());
    assert!(picker.drop_questions());
    assert!(!picker.is_renaming() && !picker.drop_questions());
    picker.handle(ctrl('x'), &chats, &layout, root.path());
    let beside = Input::Click { col: 0, row: 0 };
    let action = picker.handle(beside, &chats, &layout, root.path());
    assert_eq!((action, picker.message), (Action::Redraw, None));
    assert!(chats[0].transcript.is_file());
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
    picker.delete_unless_open(0, &chats, |_, _, _| false);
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
    picker.delete_unless_open(0, &chats, |_, _, _| true);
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
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(action, Action::AskNewFolder(0));

    let wrong = picker.open_in_new_folder(&chats[0], &old).unwrap_err();
    assert!(wrong.contains("no folder at"), "{wrong}");

    let opened = picker.open_in_new_folder(&chats[0], &new.to_string_lossy());
    let Ok(Outcome::Resume { dir, id }) = opened else {
        panic!("{opened:?}");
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
    picker.delete_unless_open(0, &chats, |_, _, _| false);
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

fn expiring_chats() -> Vec<Chat> {
    let mut chats = vec![
        chat("Garden planner idea", "/code/ideas", &["hello"]),
        chat("Weather widget", "/code/home-dashboard", &["hello"]),
    ];
    chats[0].days_left = Some(5);
    chats
}

fn is_sliding_at(picker: &Picker, chats: &[Chat], width: usize) -> bool {
    let layout = layout_for(width, 40, true);
    is_list_sliding(picker, chats, &builtin_skin(), &layout, &truecolor())
}

#[test]
fn a_narrow_list_keeps_the_chat_name_and_slides_the_notice() {
    let chats = expiring_chats();
    let mut picker = open_picker(&chats);
    let width = (60..200)
        .rev()
        .find(|&width| is_sliding_at(&picker, &chats, width))
        .unwrap();
    let still = screen_text(&picker, &chats, width, 40);
    assert!(still.contains("Garden planner idea  "), "{still}");
    assert!(!still.contains("Garden planner idea  \u{b7} Gets auto-deleted in 5 days"));
    picker.opened_at = Instant::now()
        .checked_sub(Duration::from_millis(1500 + 150 * 7 + 75))
        .unwrap();
    let moved = screen_text(&picker, &chats, width, 40);
    assert!(moved.contains("Garden planner idea  auto-del"), "{moved}");
}

#[test]
fn a_list_with_room_or_without_a_notice_stays_still() {
    let mut chats = expiring_chats();
    let picker = open_picker(&chats);
    assert!(!is_sliding_at(&picker, &chats, 200));
    let wide = screen_text(&picker, &chats, 200, 40);
    assert!(wide.contains("Garden planner idea  \u{b7} Gets auto-deleted in 5 days"));
    chats[0].days_left = None;
    assert!((20..200).all(|width| !is_sliding_at(&picker, &chats, width)));
}

#[test]
fn every_window_size_shows_the_start_of_the_name() {
    let chats = expiring_chats();
    let picker = open_picker(&chats);
    for width in 40..200 {
        let text = screen_text(&picker, &chats, width, 40);
        assert!(text.contains("Garden pla"), "{width}\n{text}");
    }
}
