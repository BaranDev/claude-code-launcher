use std::path::Path;

use crossterm::event::KeyCode;

use super::actions_list::{bar_items, list_picker_actions};
use super::rows::ListRow;
use super::{Action, Outcome, Picker, layout_for};
use crate::chats::Chat;
use crate::features::picker::tests::{
    ctrl, key, open_picker, sample_chats, screen_text, type_text,
};
use crate::term::input::Input;

fn press(picker: &mut Picker, chats: &[Chat], input: Input) -> Action {
    let layout = layout_for(120, 40, true);
    picker.handle(input, chats, &layout, Path::new("/"))
}

fn bar_texts(picker: &Picker) -> Vec<String> {
    bar_items(picker, true)
        .iter()
        .map(|item| format!("{} {}", item.key, item.label))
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
fn ctrl_g_starts_selecting_and_titles_the_list_select_chats() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    assert_eq!(press(&mut picker, &chats, ctrl('g')), Action::Redraw);
    assert!(picker.is_selecting());
    assert!(screen_text(&picker, &chats, 120, 40).contains(" SELECT CHATS "));
}

#[test]
fn enter_toggles_the_chat_instead_of_resuming_it() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    assert_eq!(
        press(&mut picker, &chats, key(KeyCode::Enter)),
        Action::Redraw
    );
    assert_eq!(picker.marked.len(), 1);
    press(&mut picker, &chats, key(KeyCode::Enter));
    assert!(picker.marked.is_empty());
}

#[test]
fn enter_on_a_group_row_still_opens_it_in_selection_mode() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker
        .organization
        .move_to_group(&[chats[0].id.clone(), chats[1].id.clone()], "auth");
    picker.update_hits(&chats);
    picker.selected = group_row_index(&picker);
    let closed_rows = picker.rows.len();
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    assert_eq!(picker.rows.len(), closed_rows + 2);
    assert!(picker.marked.is_empty());
    assert!(picker.is_selecting());
}

#[test]
fn ctrl_g_with_chats_selected_names_them_and_leaves_the_mode() {
    let root = tempfile::tempdir().unwrap();
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.launcher_dir = root.path().to_path_buf();
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    press(&mut picker, &chats, key(KeyCode::Down));
    press(&mut picker, &chats, key(KeyCode::Enter));
    press(&mut picker, &chats, ctrl('g'));
    assert!(picker.is_renaming());
    let layout = layout_for(120, 40, true);
    type_text(&mut picker, "auth", &chats, &layout);
    press(&mut picker, &chats, key(KeyCode::Enter));
    assert_eq!(picker.organization.groups.len(), 1);
    let mut members = picker.organization.groups[0].members.clone();
    members.sort();
    let mut expected = vec![chats[0].id.clone(), chats[1].id.clone()];
    expected.sort();
    assert_eq!(members, expected);
    assert!(!picker.is_selecting());
    assert!(picker.marked.is_empty());
}

#[test]
fn ctrl_g_with_nothing_selected_only_leaves_the_mode() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, ctrl('g'));
    assert!(!picker.is_selecting());
    assert!(!picker.is_renaming());
    assert!(picker.organization.groups.is_empty());
}

#[test]
fn esc_leaves_the_mode_and_clears_the_selection_without_leaving_the_picker() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    let action = press(&mut picker, &chats, key(KeyCode::Esc));
    assert_eq!(action, Action::Redraw);
    assert!(!picker.is_selecting());
    assert!(picker.marked.is_empty());
}

#[test]
fn esc_in_the_name_prompt_keeps_the_mode_and_selection() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Esc));
    assert!(!picker.is_renaming());
    assert!(picker.is_selecting());
    assert_eq!(picker.marked.len(), 1);
}

#[test]
fn selection_footer_is_the_four_mode_keys_with_the_count() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    assert_eq!(
        bar_texts(&picker),
        [
            "enter select",
            "ctrl+g group",
            "esc cancel",
            "ctrl+k actions"
        ]
    );
    press(&mut picker, &chats, key(KeyCode::Enter));
    press(&mut picker, &chats, key(KeyCode::Down));
    press(&mut picker, &chats, key(KeyCode::Enter));
    assert_eq!(
        bar_texts(&picker),
        [
            "enter select",
            "ctrl+g group 2",
            "esc cancel",
            "ctrl+k actions"
        ]
    );
}

#[test]
fn selection_actions_list_the_mode_keys_plus_move_and_filter() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    let titles: Vec<String> = list_picker_actions(&picker, true)
        .into_iter()
        .map(|group| group.title)
        .collect();
    assert_eq!(titles, ["Move", "Select", "Screen"]);
}

#[test]
fn ctrl_s_does_nothing_anymore() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    assert_eq!(press(&mut picker, &chats, ctrl('s')), Action::None);
    assert!(picker.marked.is_empty());
    assert!(!picker.is_selecting());
}

#[test]
fn ctrl_g_does_nothing_in_the_folder_view() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('n'));
    assert_eq!(press(&mut picker, &chats, ctrl('g')), Action::None);
    assert!(!picker.is_selecting());
}

#[test]
fn switching_to_the_folder_view_ends_the_selection() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    press(&mut picker, &chats, ctrl('n'));
    assert!(!picker.is_selecting());
    assert!(picker.marked.is_empty());
}

#[test]
fn ctrl_c_still_leaves_while_selecting() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    press(&mut picker, &chats, ctrl('g'));
    assert_eq!(
        press(&mut picker, &chats, ctrl('c')),
        Action::Done(Outcome::Leave)
    );
}
