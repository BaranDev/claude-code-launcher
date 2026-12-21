use std::collections::BTreeSet;
use std::path::Path;

use crossterm::event::KeyCode;

use super::directory::{PickerView, build_directory_rows, build_tree_rows};
use super::rows::ListRow;
use super::{Action, Outcome, layout_for};
use crate::chats::Chat;
use crate::features::picker::tests::{
    chat, chats_in, ctrl, key, open_picker, sample_chats, screen_text,
};
use crate::search::{Hit, Via};

fn stamped(title: &str, dir: &str, ts_ms: i64) -> Chat {
    let mut item = chat(title, dir, &[]);
    item.ts_ms = ts_ms;
    item
}

fn hits_for(chats: &[Chat]) -> Vec<Hit> {
    (0..chats.len())
        .map(|index| Hit {
            index,
            via: Via::Name,
        })
        .collect()
}

fn open_set(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|key| key.to_string()).collect()
}

fn branch(key: &str, label: &str, depth: usize, is_open: bool, count: usize) -> ListRow {
    ListRow::Branch {
        key: key.to_string(),
        label: label.to_string(),
        depth,
        is_open,
        count,
    }
}

fn chat_at(hit: usize, depth: usize) -> ListRow {
    ListRow::Chat { hit, depth }
}

fn nested_chats() -> Vec<Chat> {
    vec![
        stamped("first", "D:\\a\\b", 100),
        stamped("second", "D:\\a\\b", 200),
        stamped("third", "D:\\a\\b\\c", 300),
    ]
}

#[test]
fn a_folder_with_chats_and_a_child_folder_makes_a_branch_with_a_child_branch() {
    let chats = nested_chats();
    let closed = build_directory_rows(&hits_for(&chats), &chats, &BTreeSet::new());
    assert_eq!(closed, vec![branch("D:/a/b", "D:\\a\\b", 0, false, 3)]);
    let opened = build_directory_rows(&hits_for(&chats), &chats, &open_set(&["D:/a/b"]));
    assert_eq!(
        opened,
        vec![
            branch("D:/a/b", "D:\\a\\b", 0, true, 3),
            branch("D:/a/b/c", "c", 1, false, 1),
            chat_at(1, 1),
            chat_at(0, 1),
        ]
    );
}

#[test]
fn a_lone_deep_path_collapses_into_one_branch() {
    let chats = vec![stamped("deep", "D:\\x\\y\\z", 100)];
    let rows = build_directory_rows(&hits_for(&chats), &chats, &BTreeSet::new());
    assert_eq!(rows, vec![branch("D:/x/y/z", "D:\\x\\y\\z", 0, false, 1)]);
}

#[test]
fn unix_paths_keep_their_leading_slash_and_use_slashes() {
    let chats = vec![stamped("app", "/home/me/app", 100)];
    let rows = build_directory_rows(&hits_for(&chats), &chats, &BTreeSet::new());
    assert_eq!(
        rows,
        vec![branch("/home/me/app", "/home/me/app", 0, false, 1)]
    );
}

#[test]
fn branches_sort_by_their_newest_chat() {
    let chats = vec![
        stamped("old", "D:\\old", 100),
        stamped("new", "E:\\new", 900),
    ];
    let rows = build_directory_rows(&hits_for(&chats), &chats, &BTreeSet::new());
    let labels: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row {
            ListRow::Branch { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["E:\\new", "D:\\old"]);
}

#[test]
fn search_forces_every_ancestor_open() {
    let chats = nested_chats();
    let rows = build_tree_rows(&hits_for(&chats), &chats, &|_: &str| true);
    assert_eq!(
        rows,
        vec![
            branch("D:/a/b", "D:\\a\\b", 0, true, 3),
            branch("D:/a/b/c", "c", 1, true, 1),
            chat_at(2, 2),
            chat_at(1, 1),
            chat_at(0, 1),
        ]
    );
}

#[test]
fn ctrl_d_opens_the_directory_view_and_a_second_press_keeps_the_selected_chat() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    let before = picker.find_selected_chat();
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    assert_eq!(picker.view, PickerView::Directory);
    assert!(matches!(picker.rows[0], ListRow::Branch { .. }));
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    assert_eq!(picker.view, PickerView::Chats);
    assert_eq!(picker.find_selected_chat(), before);
}

#[test]
fn enter_on_a_branch_toggles_it() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    picker.selected = 0;
    let closed_rows = picker.rows.len();
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert!(matches!(
        picker.rows[0],
        ListRow::Branch { is_open: true, .. }
    ));
    assert!(picker.rows.len() > closed_rows);
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(picker.rows.len(), closed_rows);
}

#[test]
fn enter_on_a_chat_resumes_it_like_the_chats_view() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["work"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, root.path());
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(
        action,
        Action::Done(Outcome::Resume {
            dir: chats[0].dir.clone(),
            id: chats[0].id.clone(),
        })
    );
}

#[test]
fn favorites_show_no_star_in_the_directory_view() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('f'), &chats, &layout, Path::new("/"));
    assert!(screen_text(&picker, &chats, 120, 40).contains("★ VEE Frontend Chat"));
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    let shown = screen_text(&picker, &chats, 120, 40);
    assert!(shown.contains("VEE Frontend Chat"));
    assert!(!shown.contains("★ VEE Frontend Chat"));
}

#[test]
fn favorite_and_rename_shortcuts_do_nothing_in_the_directory_view() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    assert_eq!(
        picker.handle(ctrl('f'), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert_eq!(
        picker.handle(ctrl('r'), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert!(!picker.is_renaming());
    assert!(picker.organization.favorite_chats.is_empty());
}

#[test]
fn the_list_title_reads_by_folder_in_the_directory_view() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert!(screen_text(&picker, &chats, 120, 40).contains(" RECENT CHATS "));
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    let shown = screen_text(&picker, &chats, 120, 40);
    assert!(shown.contains(" BY FOLDER "));
    assert!(!shown.contains(" RECENT CHATS "));
}

#[test]
fn ctrl_d_does_nothing_in_the_folder_picker() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.open_folder_view(&chats);
    assert_eq!(
        picker.handle(ctrl('d'), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert_eq!(picker.view, PickerView::Chats);
}
