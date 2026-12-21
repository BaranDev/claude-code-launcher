use std::path::Path;

use crossterm::event::KeyCode;

use super::actions_list::{bar_items, list_picker_actions};
use super::{Action, Picker, layout_for};
use crate::chats::Chat;
use crate::features::picker::tests::{ctrl, key, open_picker, sample_chats, type_text};

const REPLAY_TEXT: &str = "ctrl+l replay intro";

fn listed_texts(picker: &Picker, has_chats: bool) -> Vec<String> {
    list_picker_actions(picker, has_chats)
        .into_iter()
        .flat_map(|group| group.items)
        .map(|item| format!("{} {}", item.key, item.label))
        .collect()
}

fn bar_texts(picker: &Picker, has_chats: bool) -> Vec<String> {
    bar_items(picker, has_chats)
        .iter()
        .map(|item| format!("{} {}", item.key, item.label))
        .collect()
}

fn enter_folder_mode(picker: &mut Picker, chats: &[Chat]) {
    picker.query = "@folder ".to_string();
    picker.cursor = picker.query.chars().count();
    picker.update_hits(chats);
}

#[test]
fn ctrl_l_asks_for_the_intro_replay_and_keeps_the_picker_state() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    type_text(&mut picker, "vee", &chats, &layout);
    let (query, cursor, selected, scroll) = (
        picker.query.clone(),
        picker.cursor,
        picker.selected,
        picker.scroll,
    );
    assert_eq!(
        picker.handle(ctrl('l'), &chats, &layout, Path::new("/")),
        Action::ReplayIntro
    );
    assert_eq!(picker.query, query);
    assert_eq!(picker.cursor, cursor);
    assert_eq!(picker.selected, selected);
    assert_eq!(picker.scroll, scroll);
    assert!(!picker.is_folder_view);
}

#[test]
fn ctrl_l_keeps_the_directory_tab() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    assert!(picker.is_directory_view());
    assert_eq!(
        picker.handle(ctrl('l'), &chats, &layout, Path::new("/")),
        Action::ReplayIntro
    );
    assert!(picker.is_directory_view());
}

#[test]
fn ctrl_l_is_ignored_in_folder_mode() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    enter_folder_mode(&mut picker, &chats);
    assert!(picker.is_folder_view);
    assert_eq!(
        picker.handle(ctrl('l'), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert!(picker.is_folder_view);
}

#[test]
fn ctrl_l_is_ignored_while_picking_chats_for_a_group() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('g'), &chats, &layout, Path::new("/"));
    assert!(picker.is_selecting());
    assert_eq!(
        picker.handle(ctrl('l'), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert!(picker.is_selecting());
}

#[test]
fn actions_list_offers_the_replay_and_the_bar_does_not() {
    let chats = sample_chats();
    let picker = open_picker(&chats);
    assert!(listed_texts(&picker, true).contains(&REPLAY_TEXT.to_string()));
    assert!(!bar_texts(&picker, true).contains(&REPLAY_TEXT.to_string()));
}

#[test]
fn actions_list_offers_the_replay_on_the_empty_start_screen() {
    let picker = open_picker(&[]);
    assert!(listed_texts(&picker, false).contains(&REPLAY_TEXT.to_string()));
    assert!(!bar_texts(&picker, false).contains(&REPLAY_TEXT.to_string()));
}

#[test]
fn actions_list_offers_the_replay_in_the_directory_tab() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    assert!(listed_texts(&picker, true).contains(&REPLAY_TEXT.to_string()));
    assert!(!bar_texts(&picker, true).contains(&REPLAY_TEXT.to_string()));
}

#[test]
fn folder_mode_actions_do_not_offer_the_replay() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    enter_folder_mode(&mut picker, &chats);
    assert!(!listed_texts(&picker, true).contains(&REPLAY_TEXT.to_string()));
}
