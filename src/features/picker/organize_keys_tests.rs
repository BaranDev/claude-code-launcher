use std::path::Path;

use crossterm::event::KeyCode;

use super::actions_list::list_picker_actions;
use super::rows::ListRow;
use super::{Action, Picker, layout_for};
use crate::chats::Chat;
use crate::features::actions::ActionItem;
use crate::features::picker::tests::{
    ctrl, key, open_picker, sample_chats, screen_text, type_text,
};

fn many_chats(count: usize) -> Vec<Chat> {
    (0..count)
        .map(|index| {
            let mut item = crate::features::picker::tests::chat(
                &format!("Chat {index:03}"),
                "/work/alpha",
                &["hello"],
            );
            item.id = format!("session-{index:03}");
            item.ts_ms = 1_765_000_000_000 - index as i64 * 60_000;
            item
        })
        .collect()
}

fn listed_items(picker: &Picker) -> Vec<ActionItem> {
    list_picker_actions(picker, true)
        .into_iter()
        .flat_map(|group| group.items)
        .collect()
}

fn group_row_index(picker: &Picker) -> usize {
    picker
        .rows
        .iter()
        .position(|row| matches!(row, ListRow::Group { .. }))
        .expect("a group row")
}

#[test]
fn ctrl_f_moves_the_chat_to_the_top_and_saves_the_groups_file() {
    let root = tempfile::tempdir().unwrap();
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.launcher_dir = root.path().to_path_buf();
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    picker.handle(ctrl('f'), &chats, &layout, root.path());
    assert_eq!(picker.selected, 0);
    assert_eq!(picker.find_selected_chat(), Some(1));
    assert!(root.path().join("groups.toml").is_file());
}

#[test]
fn favorite_chat_shows_a_star_before_its_title() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('f'), &chats, &layout, Path::new("/"));
    assert!(screen_text(&picker, &chats, 120, 40).contains("★ VEE Frontend Chat"));
}

#[test]
fn ctrl_g_then_enter_picks_chats_and_ctrl_g_groups_them() {
    let root = tempfile::tempdir().unwrap();
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.launcher_dir = root.path().to_path_buf();
    picker.handle(ctrl('g'), &chats, &layout, root.path());
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    picker.handle(ctrl('g'), &chats, &layout, root.path());
    type_text(&mut picker, "auth", &chats, &layout);
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(picker.organization.groups.len(), 1);
    let group = &picker.organization.groups[0];
    assert_eq!(group.name, "auth");
    let mut members = group.members.clone();
    members.sort();
    let mut expected = vec![chats[0].id.clone(), chats[1].id.clone()];
    expected.sort();
    assert_eq!(members, expected);
}

#[test]
fn escape_cancels_the_group_name_and_keeps_the_selection() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('g'), &chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    picker.handle(ctrl('g'), &chats, &layout, Path::new("/"));
    type_text(&mut picker, "auth", &chats, &layout);
    picker.handle(key(KeyCode::Esc), &chats, &layout, Path::new("/"));
    assert!(picker.organization.groups.is_empty());
    assert!(!picker.is_renaming());
    assert!(picker.is_selecting());
    assert_eq!(picker.marked.len(), 1);
}

#[test]
fn ctrl_r_on_a_group_row_renames_it() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker
        .organization
        .move_to_group(&[chats[0].id.clone()], "old");
    picker.update_hits(&chats);
    picker.selected = group_row_index(&picker);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    for _ in 0..3 {
        picker.handle(key(KeyCode::Backspace), &chats, &layout, Path::new("/"));
    }
    type_text(&mut picker, "new name", &chats, &layout);
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(picker.organization.groups[0].name, "new name");
}

#[test]
fn ctrl_x_on_a_group_row_removes_it_and_its_chats_return() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker
        .organization
        .move_to_group(&[chats[0].id.clone(), chats[1].id.clone()], "auth");
    picker.update_hits(&chats);
    picker.selected = group_row_index(&picker);
    picker.handle(ctrl('x'), &chats, &layout, Path::new("/"));
    assert!(picker.organization.groups.is_empty());
    assert_eq!(picker.rows.len(), chats.len());
}

#[test]
fn enter_on_a_group_row_opens_and_closes_it() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker
        .organization
        .move_to_group(&[chats[0].id.clone(), chats[1].id.clone()], "auth");
    picker.update_hits(&chats);
    picker.selected = group_row_index(&picker);
    let closed_rows = picker.rows.len();
    assert_eq!(
        picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/")),
        Action::Redraw
    );
    assert_eq!(picker.rows.len(), closed_rows + 2);
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(picker.rows.len(), closed_rows);
}

#[test]
fn a_hundred_and_twenty_chats_page_fifty_then_a_hundred() {
    let chats = many_chats(120);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert!(screen_text(&picker, &chats, 120, 40).contains("50 / 120"));
    for _ in 0..49 {
        picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    }
    assert!(screen_text(&picker, &chats, 120, 40).contains("100 / 120"));
}

#[test]
fn chats_view_hints_list_the_organize_keys() {
    let chats = sample_chats();
    let picker = open_picker(&chats);
    let hints = listed_items(&picker);
    let has = |key_name: &str, action: &str| {
        hints
            .iter()
            .any(|hint| hint.key == key_name && hint.label == action)
    };
    assert!(has("ctrl+f", "favorite"));
    assert!(has("ctrl+g", "group"));
    assert!(!has("ctrl+s", "mark"));
}

#[test]
fn chats_view_hints_offer_the_folder_view_on_ctrl_d() {
    let chats = sample_chats();
    let picker = open_picker(&chats);
    let hints = listed_items(&picker);
    assert!(
        hints
            .iter()
            .any(|hint| hint.key == "ctrl+d" && hint.label == "folder view")
    );
}

#[test]
fn directory_view_hints_drop_the_organize_keys_and_offer_chats_on_ctrl_d() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    let hints = listed_items(&picker);
    let has = |key_name: &str| hints.iter().any(|hint| hint.key == key_name);
    assert!(!has("ctrl+f"));
    assert!(!has("ctrl+s"));
    assert!(!has("ctrl+g"));
    assert!(!has("ctrl+r"));
    assert!(
        hints
            .iter()
            .any(|hint| hint.key == "ctrl+d" && hint.label == "all chats")
    );
}
