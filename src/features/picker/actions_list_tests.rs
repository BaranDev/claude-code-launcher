use std::path::Path;

use crossterm::event::KeyCode;

use super::actions_list::{bar_items, list_picker_actions};
use super::rows::ListRow;
use super::{Picker, layout_for};
use crate::chats::Chat;
use crate::features::actions::describe_bar;
use crate::features::picker::tests::{
    ctrl, key, open_picker, sample_chats, screen_text, truecolor, type_text,
};
use crate::skin::builtin_skin;

fn bar_texts(picker: &Picker, has_chats: bool) -> Vec<String> {
    bar_items(picker, has_chats)
        .iter()
        .map(|item| format!("{} {}", item.key, item.label))
        .collect()
}

fn listed_texts(picker: &Picker, has_chats: bool) -> Vec<String> {
    list_picker_actions(picker, has_chats)
        .into_iter()
        .flat_map(|group| group.items)
        .map(|item| format!("{} {}", item.key, item.label))
        .collect()
}

fn row_index_of(picker: &Picker, wanted: fn(&ListRow) -> bool) -> usize {
    picker
        .rows
        .iter()
        .position(wanted)
        .expect("a row of that kind")
}

fn chat_row_index(picker: &Picker) -> usize {
    row_index_of(picker, |row| matches!(row, ListRow::Chat { .. }))
}

fn group_row_index(picker: &Picker) -> usize {
    row_index_of(picker, |row| matches!(row, ListRow::Group { .. }))
}

fn branch_row_index(picker: &Picker) -> usize {
    row_index_of(picker, |row| matches!(row, ListRow::Branch { .. }))
}

fn grouped_picker(chats: &[Chat]) -> Picker {
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(chats);
    picker.handle(ctrl('g'), chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Enter), chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Down), chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Enter), chats, &layout, Path::new("/"));
    picker.handle(ctrl('g'), chats, &layout, Path::new("/"));
    type_text(&mut picker, "auth", chats, &layout);
    picker.handle(key(KeyCode::Enter), chats, &layout, Path::new("/"));
    picker
}

fn to_group_row(picker: &mut Picker) {
    picker.selected = group_row_index(picker);
}

#[test]
fn chat_row_bar_is_resume_favorite_group_new_chat_settings_actions_shell() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.selected = chat_row_index(&picker);
    assert_eq!(
        bar_texts(&picker, true),
        [
            "enter resume",
            "ctrl+f favorite",
            "ctrl+g group",
            "ctrl+e chat tools",
            "ctrl+d folder view",
            "ctrl+n new chat",
            "ctrl+o settings",
            "ctrl+k actions",
            "esc shell",
        ]
    );
}

#[test]
fn closed_group_row_bar_offers_open_rename_ungroup_favorite() {
    let chats = sample_chats();
    let mut picker = grouped_picker(&chats);
    to_group_row(&mut picker);
    assert_eq!(
        bar_texts(&picker, true),
        [
            "enter open",
            "ctrl+r rename",
            "ctrl+x ungroup",
            "ctrl+f favorite",
            "ctrl+d folder view",
            "ctrl+k actions",
            "esc shell",
        ]
    );
}

#[test]
fn open_group_row_bar_says_close_instead_of_open() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = grouped_picker(&chats);
    to_group_row(&mut picker);
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(bar_texts(&picker, true)[0], "enter close");
}

#[test]
fn chat_row_bar_has_no_mark_key() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.selected = chat_row_index(&picker);
    assert_eq!(
        bar_texts(&picker, true),
        [
            "enter resume",
            "ctrl+f favorite",
            "ctrl+g group",
            "ctrl+e chat tools",
            "ctrl+d folder view",
            "ctrl+n new chat",
            "ctrl+o settings",
            "ctrl+k actions",
            "esc shell",
        ]
    );
    assert!(!listed_texts(&picker, true).contains(&"ctrl+s mark".to_string()));
}

#[test]
fn folder_view_chat_row_bar_offers_resume_chats_actions_shell() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    picker.selected = chat_row_index(&picker);
    assert_eq!(
        bar_texts(&picker, true),
        [
            "enter resume",
            "ctrl+d all chats",
            "ctrl+k actions",
            "esc shell"
        ]
    );
}

#[test]
fn folder_view_branch_row_bar_says_open_or_close() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    picker.selected = branch_row_index(&picker);
    assert_eq!(bar_texts(&picker, true)[0], "enter open");
    picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(bar_texts(&picker, true)[0], "enter close");
}

#[test]
fn folder_mode_bar_is_its_short_list_plus_actions() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('n'), &chats, &layout, Path::new("/"));
    assert_eq!(
        bar_texts(&picker, true),
        [
            "enter new chat here",
            "tab open folder",
            "esc back",
            "ctrl+k actions",
        ]
    );
}

#[test]
fn the_old_view_has_no_tools() {
    let mut picker = Picker::new();
    picker.has_tools = false;
    let groups = list_picker_actions(&picker, false);
    assert!(
        groups
            .iter()
            .flat_map(|group| &group.items)
            .all(|item| item.key != "ctrl+e")
    );
}

#[test]
fn no_chats_bar_offers_new_chat_settings_actions_shell() {
    let picker = Picker::new();
    assert_eq!(
        bar_texts(&picker, false),
        [
            "ctrl+n new chat",
            "ctrl+o settings",
            "ctrl+e search all",
            "ctrl+k actions",
            "esc shell"
        ]
    );
}

fn assert_bar_is_listed(picker: &Picker) {
    let listed = listed_texts(picker, true);
    for entry in bar_texts(picker, true) {
        assert!(listed.contains(&entry), "{entry} missing from {listed:?}");
    }
}

#[test]
fn every_bar_entry_is_listed_on_a_chat_row() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.selected = chat_row_index(&picker);
    assert_bar_is_listed(&picker);
}

#[test]
fn every_bar_entry_is_listed_on_a_group_row() {
    let chats = sample_chats();
    let mut picker = grouped_picker(&chats);
    to_group_row(&mut picker);
    assert_bar_is_listed(&picker);
}

#[test]
fn every_bar_entry_is_listed_in_folder_view() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    picker.selected = chat_row_index(&picker);
    assert_bar_is_listed(&picker);
}

#[test]
fn every_bar_entry_is_listed_in_folder_mode_and_with_no_chats() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('n'), &chats, &layout, Path::new("/"));
    assert_bar_is_listed(&picker);
    assert_bar_is_listed(&Picker::new());
}

#[test]
fn ctrl_k_lists_group_only_actions_only_on_a_group_row() {
    let chats = sample_chats();
    let mut picker = grouped_picker(&chats);
    picker.selected = chat_row_index(&picker);
    assert!(!listed_texts(&picker, true).contains(&"ctrl+x ungroup".to_string()));
    to_group_row(&mut picker);
    assert!(listed_texts(&picker, true).contains(&"ctrl+x ungroup".to_string()));
}

#[test]
fn ctrl_k_opens_the_box_and_esc_or_ctrl_k_close_it_without_moving_selection_or_query() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "VEE", &chats, &layout);
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    let (query, selected) = (picker.query.clone(), picker.selected);
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    assert!(picker.is_actions_open());
    assert_eq!(
        (picker.query.clone(), picker.selected),
        (query.clone(), selected)
    );
    picker.handle(key(KeyCode::Esc), &chats, &layout, Path::new("/"));
    assert!(!picker.is_actions_open());
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    assert!(!picker.is_actions_open());
    assert_eq!((picker.query.clone(), picker.selected), (query, selected));
}

#[test]
fn keys_while_the_box_is_open_do_not_reach_the_list() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    let before = picker.query.clone();
    picker.handle(key(KeyCode::Char('x')), &chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    assert_eq!(picker.query, before);
    assert_eq!(picker.selected, 0);
    assert!(picker.is_actions_open());
}

#[test]
fn ctrl_k_during_rename_lists_the_rename_keys() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.selected = chat_row_index(&picker);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    assert!(picker.is_actions_open());
    let listed = listed_texts(&picker, true);
    assert!(listed.contains(&"enter save".to_string()));
    assert!(listed.contains(&"esc cancel".to_string()));
    assert!(!listed.contains(&"ctrl+x ungroup".to_string()));
}

#[test]
fn open_box_renders_its_title_and_the_listed_keys() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('k'), &chats, &layout, Path::new("/"));
    let skin = builtin_skin();
    let placed = picker
        .place_actions(true, (120, 40), &skin.colors, &truecolor())
        .expect("box placed");
    let text: String = placed.rows.join("\n");
    assert!(text.contains("Actions"), "{text}");
    assert!(text.contains("Ctrl+N"), "{text}");
    assert!(screen_text(&picker, &chats, 200, 40).contains("ctrl+k actions"));
}

#[test]
fn footer_text_matches_the_bar_for_the_chat_row() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.selected = chat_row_index(&picker);
    let bar = describe_bar(&bar_items(&picker, true));
    assert_eq!(
        bar,
        "enter resume   ctrl+f favorite   ctrl+g group   ctrl+e chat tools   ctrl+d folder view   ctrl+n new chat   ctrl+o settings   ctrl+k actions   esc shell"
    );
}
