use std::path::Path;

use crossterm::event::KeyCode;

use super::layout::{Layout, layout_for, layout_for_view};
use super::tabs::{TAB_HEIGHT, find_tab_rects};
use super::tests::{chat, ctrl, key, open_picker, sample_chats, truecolor, visible_text};
use super::{Picker, render_picker};
use crate::chats::Chat;
use crate::skin::builtin_skin;
use crate::term::BOLD;
use crate::term::input::Input;
use crate::ui::Rect;

fn raw_text(picker: &Picker, chats: &[Chat], layout: &Layout) -> String {
    let skin = builtin_skin();
    render_picker(picker, chats, &skin, &[], layout, &truecolor()).join("\n")
}

fn shown_text(picker: &Picker, chats: &[Chat], layout: &Layout) -> String {
    raw_text(picker, chats, layout)
        .lines()
        .map(visible_text)
        .collect::<Vec<_>>()
        .join("\n")
}

fn click(col: usize, row: usize) -> Input {
    Input::Click {
        col: col as u16,
        row: row as u16,
    }
}

fn is_bold_label(raw: &str, label: &str) -> bool {
    raw.contains(&format!("{BOLD}{label}"))
}

#[test]
fn chats_view_shows_both_tabs_with_all_chats_highlighted() {
    let chats = sample_chats();
    let picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    let raw = raw_text(&picker, &chats, &layout);
    let shown = shown_text(&picker, &chats, &layout);
    assert!(shown.contains("All Chats"), "{shown}");
    assert!(shown.contains("Folder View"), "{shown}");
    assert!(is_bold_label(&raw, "All Chats"));
    assert!(!is_bold_label(&raw, "Folder View"));
}

#[test]
fn ctrl_d_moves_the_highlight_to_folder_view() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    picker.handle(ctrl('d'), &chats, &layout, Path::new("/"));
    let raw = raw_text(&picker, &chats, &layout);
    assert!(is_bold_label(&raw, "Folder View"));
    assert!(!is_bold_label(&raw, "All Chats"));
    assert!(shown_text(&picker, &chats, &layout).contains(" BY FOLDER "));
}

#[test]
fn active_tab_opens_into_the_list_border() {
    let chats = sample_chats();
    let picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    let tabs = layout.tabs.expect("tabs in chats view");
    let rows: Vec<String> = raw_text(&picker, &chats, &layout)
        .lines()
        .map(visible_text)
        .collect();
    let junction = &rows[layout.list.y];
    let open_cell = junction.chars().nth(tabs[0].x).unwrap();
    let closing_cell = junction.chars().nth(tabs[0].x + tabs[0].w - 1).unwrap();
    assert_eq!(open_cell, '┘', "{junction:?}");
    assert_eq!(closing_cell, '└', "{junction:?}");
}

#[test]
fn list_box_moves_down_by_the_tab_height_and_loses_those_rows() {
    let with_tabs = layout_for(120, 40, true);
    let without_tabs = layout_for_view(120, 40, true, true);
    assert!(with_tabs.tabs.is_some());
    assert!(without_tabs.tabs.is_none());
    assert_eq!(with_tabs.list.y, without_tabs.list.y + TAB_HEIGHT);
    assert_eq!(with_tabs.list.h + TAB_HEIGHT, without_tabs.list.h);
    assert_eq!(with_tabs.list.bottom(), without_tabs.list.bottom());
}

#[test]
fn details_box_keeps_its_full_height() {
    let with_tabs = layout_for(120, 40, true);
    let without_tabs = layout_for_view(120, 40, true, true);
    assert_eq!(with_tabs.details, without_tabs.details);
    assert!(with_tabs.details.is_some());
}

#[test]
fn a_short_window_drops_the_tabs() {
    assert!(layout_for(120, 13, true).tabs.is_none());
    assert!(layout_for(120, 14, true).tabs.is_some());
}

#[test]
fn a_list_too_narrow_for_both_tabs_drops_them() {
    let list = |w| Rect {
        x: 0,
        y: 0,
        w,
        h: 10,
    };
    assert!(find_tab_rects(list(30)).is_none());
    assert!(find_tab_rects(list(31)).is_some());
}

#[test]
fn no_chats_means_no_tabs() {
    assert!(layout_for(120, 40, false).tabs.is_none());
}

#[test]
fn folder_mode_hides_the_tabs() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.query = "@folder ".to_string();
    picker.update_hits(&chats);
    let layout = layout_for_view(120, 40, true, picker.is_folder_view);
    assert!(layout.tabs.is_none());
    let shown = shown_text(&picker, &chats, &layout);
    assert!(!shown.contains("All Chats"), "{shown}");
    assert!(!shown.contains("Folder View"), "{shown}");
}

#[test]
fn clicking_the_folder_view_tab_switches_the_view() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    let folder_tab = layout.tabs.expect("tabs")[1];
    let action = picker.handle(
        click(folder_tab.x + 1, folder_tab.y + 1),
        &chats,
        &layout,
        Path::new("/"),
    );
    assert_eq!(action, super::Action::Redraw);
    assert!(picker.is_directory_view());
}

#[test]
fn clicking_the_active_tab_keeps_the_view() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    let all_tab = layout.tabs.expect("tabs")[0];
    let action = picker.handle(
        click(all_tab.x + 1, all_tab.y),
        &chats,
        &layout,
        Path::new("/"),
    );
    assert_eq!(action, super::Action::None);
    assert!(!picker.is_directory_view());
}

#[test]
fn clicking_the_first_list_row_after_the_move_selects_row_zero() {
    let chats = vec![
        chat("alpha", "/work/alpha", &[]),
        chat("beta", "/work/beta", &[]),
    ];
    let mut picker = open_picker(&chats);
    let layout = layout_for(120, 40, true);
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 1);
    let area = layout.list_area();
    picker.handle(click(area.x + 1, area.y), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 0);
}
