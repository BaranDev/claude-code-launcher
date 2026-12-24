use std::path::Path;

use crossterm::event::KeyCode;
use jiff::civil::date;

use super::layout::Mode;
use super::manager_rows::describe_day;
use super::rows::RowKey;
use super::tests::{ctrl, key, open_picker, sample_chats, truecolor, type_text, visible_text};
use super::{Action, FOLDER_TOKEN, Outcome, Picker, render_picker};
use crate::chats::Chat;
use crate::skin::builtin_skin;
use crate::text;

fn open_manager(chats: &[Chat]) -> Picker {
    let mut picker = open_picker(chats);
    picker.is_manager = true;
    picker
}

fn shown(picker: &Picker, chats: &[Chat], size: (usize, usize)) -> String {
    let layout = picker.find_layout(size, !chats.is_empty());
    let rows = render_picker(picker, chats, &builtin_skin(), &[], &layout, &truecolor());
    let rows: Vec<String> = rows.iter().map(|row| visible_text(row)).collect();
    rows.join("\n")
}

#[test]
fn the_home_of_the_agent_manager_has_no_boxes_around_its_lists() {
    let chats = sample_chats();
    let text = shown(&open_manager(&chats), &chats, (130, 40));
    for expected in ["Your chats", "By folder", "You can", " Ctrl+E  chat menu"] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    for old in [
        "DETAILS",
        "RECENT",
        "SEARCH",
        "name search enabled",
        "@name",
    ] {
        assert!(!text.contains(old), "{old}: {text}");
    }
    assert_eq!(text.matches('╭').count(), 1, "{text}");
}

#[test]
fn the_choices_of_a_chat_hide_while_a_question_is_open() {
    let chats = sample_chats();
    let size = (130, 40);
    for letter in ['x', 'r'] {
        let mut picker = open_manager(&chats);
        assert!(shown(&picker, &chats, size).contains("Open it"));
        let layout = picker.find_layout(size, true);
        picker.handle(ctrl(letter), &chats, &layout, Path::new(""));
        assert!(!shown(&picker, &chats, size).contains("Open it"));
    }
}

#[test]
fn days_have_plain_names() {
    let noon = |day: jiff::civil::Date| {
        let zone = jiff::tz::TimeZone::system();
        let moment = day.at(12, 0, 0, 0).to_zoned(zone).unwrap();
        moment.timestamp().as_millisecond()
    };
    let today = date(2026, 12, 22);
    for (day, name) in [
        (date(2026, 12, 23), "Today"),
        (today, "Today"),
        (date(2026, 12, 21), "Yesterday"),
        (date(2026, 12, 16), "This week"),
        (date(2026, 12, 15), "December"),
        (date(2025, 11, 3), "Nov 2025"),
    ] {
        assert_eq!(describe_day(noon(day), today), name);
    }
}

#[test]
fn a_chat_shows_what_it_needs_in_words() {
    let mut chats = sample_chats();
    chats[1].days_left = Some(5);
    let mut picker = open_manager(&chats);
    let first = chats[0].id.clone();
    let note = "needs your answer".to_string();
    picker.live_notes.insert(first, note);
    let wide = shown(&picker, &chats, (180, 40));
    assert!(wide.contains("● needs you"), "{wide}");
    assert!(wide.contains("Claude asks you something"), "{wide}");
    assert!(wide.contains("auto-deleted in 5 days"), "{wide}");
    chats[1].title = "a very long name that needs all the room it can get in this row".to_string();
    let narrow = shown(&picker, &chats, (100, 40));
    assert!(narrow.contains("5 days left"), "{narrow}");
    assert!(narrow.contains("a very long name"), "{narrow}");
}

#[test]
fn the_default_search_words_are_never_shown_or_erased() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((120, 40), true);
    let press = |picker: &mut Picker, code| {
        picker.handle(key(code), &chats, &layout, Path::new("/"));
    };
    for code in [KeyCode::Backspace, KeyCode::Home, KeyCode::Left] {
        press(&mut picker, code);
        assert_eq!((picker.query.as_str(), picker.cursor), ("@name ", 6));
    }
    press(&mut picker, KeyCode::Char('x'));
    assert_eq!(picker.query, "@name x");
    let text = shown(&picker, &chats, (120, 40));
    assert!(text.contains("found"), "{text}");
    assert!(!text.contains("@name"), "{text}");
}

#[test]
fn a_new_chat_asks_where_to_start() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((120, 40), true);
    picker.handle(ctrl('n'), &chats, &layout, Path::new("/"));
    let text = shown(&picker, &chats, (120, 40));
    assert!(text.contains("Where should the new chat start?"), "{text}");
    assert!(!text.contains("@folder"), "{text}");
}

#[test]
fn home_still_offers_a_folder_while_the_first_chat_has_no_message() {
    let mut picker = open_manager(&[]);
    picker.show_every_chat(&[], None);
    picker.refresh_after_visit(&[], None);
    let text = shown(&picker, &[], (120, 40));
    assert!(text.contains("Where should the new chat start?"), "{text}");
    let chats = sample_chats();
    picker.show_every_chat(&chats, None);
    picker.refresh_after_visit(&chats, None);
    let text = shown(&picker, &chats, (120, 40));
    assert!(text.contains(&chats[0].title), "{text}");
}

#[test]
fn the_new_home_fits_every_window() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    for has_message in [false, true] {
        picker.message = has_message.then(|| "something".to_string());
        for (width, height) in (20..150)
            .step_by(7)
            .flat_map(|w| (6..45).map(move |h| (w, h)))
        {
            let layout = picker.find_layout((width, height), true);
            assert!(layout.list_area().h > 0, "{width}x{height}");
            let lines = shown(&picker, &chats, (width, height));
            assert_eq!(lines.lines().count(), height, "{width}x{height}");
            assert!(lines.lines().all(|line| text::width(line) <= width));
            assert!(layout.mode != Mode::TooSmall, "{width}x{height}");
        }
    }
}

#[test]
fn a_typed_path_lists_folders_in_the_search_box() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("shop")).unwrap();
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((120, 40), true);
    let typed = root.path().join("sh").display().to_string();
    for letter in typed.chars() {
        let press = key(KeyCode::Char(letter));
        picker.handle(press, &chats, &layout, Path::new("/"));
    }
    assert!(picker.is_folder_view);
    assert!(picker.folders.rows[0].dir.ends_with("shop"));
    picker.handle(key(KeyCode::Esc), &chats, &layout, Path::new("/"));
    assert!(!picker.is_folder_view);
}

#[test]
fn a_search_without_a_match_says_what_to_do_next() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((120, 40), true);
    let press =
        |picker: &mut Picker, code| picker.handle(key(code), &chats, &layout, Path::new("/"));
    for letter in "zzqx".chars() {
        press(&mut picker, KeyCode::Char(letter));
    }
    let text = shown(&picker, &chats, (120, 40));
    for expected in [
        "No chat is called zzqx",
        "look inside every chat for it",
        "clear the search",
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    let inside = Action::SearchInside("zzqx".to_string());
    assert_eq!(press(&mut picker, KeyCode::Enter), inside);
    assert_eq!(press(&mut picker, KeyCode::Esc), Action::Redraw);
    assert_eq!(picker.shown_count(), chats.len());
    let leave = Action::Done(Outcome::Leave);
    assert_eq!(press(&mut picker, KeyCode::Esc), leave);
}

#[test]
fn a_folder_that_is_not_there_only_offers_what_works() {
    let chats = sample_chats();
    for (typed, chats, can_make, esc) in [
        ("xyzq", &chats[..], false, "back to your chats"),
        ("xyzq", &[], false, "close the launcher"),
        ("/xyzq", &chats[..], true, "back to your chats"),
    ] {
        let mut picker = open_manager(chats);
        picker.query = format!("{FOLDER_TOKEN}{typed}");
        picker.cursor = picker.query.chars().count();
        picker.update_hits(chats);
        let text = shown(&picker, chats, (120, 40));
        assert!(text.contains("There is no folder called"), "{text}");
        assert_eq!(text.contains("make it and start"), can_make, "{text}");
        assert!(text.contains(esc), "{text}");
    }
}

#[test]
fn picking_chats_leaves_no_hidden_tabs_to_click() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((130, 40), true);
    assert!(layout.tabs.is_some());
    picker.handle(ctrl('g'), &chats, &layout, Path::new(""));
    assert!(picker.find_layout((130, 40), true).tabs.is_none());
}

#[test]
fn the_folder_tree_offers_only_what_works_there() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((130, 40), true);
    picker.handle(ctrl('d'), &chats, &layout, Path::new(""));
    let text = shown(&picker, &chats, (130, 40));
    assert!(text.contains("Read, undo, transfer"), "{text}");
    assert!(!text.contains("Mark as favorite"), "{text}");
}

#[test]
fn a_long_status_fits_the_narrowest_list() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let note = "stopped with an error".to_string();
    picker.live_notes.insert(chats[0].id.clone(), note);
    for width in 20..60 {
        assert!(shown(&picker, &chats, (width, 12)).contains(&chats[0].title[..3]));
    }
}

#[test]
fn opening_a_folder_never_moves_the_folder_itself() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((120, 40), true);
    let press = |picker: &mut Picker, input| {
        picker.handle(input, &chats, &layout, Path::new("/"));
        shown(picker, &chats, (120, 40))
    };
    let find_column = |text: &str, words: &str| {
        let line = text.lines().find(|line| line.contains(words)).unwrap();
        line[..line.find(words).unwrap()].chars().count()
    };
    press(&mut picker, ctrl('d'));
    press(&mut picker, key(KeyCode::Up));
    let closed = press(&mut picker, key(KeyCode::Enter));
    let opened = press(&mut picker, key(KeyCode::Enter));
    assert!(!closed.contains("Dec 2025"), "{closed}");
    assert!(opened.contains("Dec 2025"), "{opened}");
    let folder = find_column(&opened, "D:\\git clones");
    assert_eq!(find_column(&closed, "D:\\git clones"), folder);
    assert_eq!(find_column(&opened, "VEE Frontend"), folder + 2, "{opened}");
}

#[test]
fn home_shows_every_chat_again_after_one_was_opened() {
    let chats = sample_chats();
    let mut picker = open_manager(&chats);
    let layout = picker.find_layout((130, 40), true);
    let wanted = &chats[1];
    type_text(&mut picker, &wanted.title, &chats, &layout);
    assert_eq!(picker.shown_count(), 1);
    picker.show_every_chat(&chats, Some(&wanted.id));
    assert_eq!(picker.shown_count(), chats.len());
    let selected = picker.find_selected_chat().unwrap();
    assert_eq!(chats[selected].id, wanted.id);
    let group_id = picker
        .organization
        .move_to_group(std::slice::from_ref(&wanted.id), "Pair");
    picker.show_every_chat(&chats, Some(&wanted.id));
    let selected = picker.selected_key(&chats);
    assert_eq!(selected, Some(RowKey::Group(group_id)));
    picker.handle(ctrl('n'), &chats, &layout, Path::new(""));
    assert!(picker.is_folder_view);
    picker.show_every_chat(&chats, None);
    assert!(!picker.is_folder_view);
    assert_eq!(picker.selected, 0);
}

#[test]
fn enter_starts_the_first_chat_in_the_folder_the_launcher_opened_from() {
    let mut picker = open_manager(&[]);
    picker.open(&[]);
    let layout = picker.find_layout((120, 40), false);
    let start = std::env::current_dir().unwrap();
    let name = start.file_name().unwrap().to_string_lossy().into_owned();
    let text = shown(&picker, &[], (120, 40));
    assert!(text.contains(&name), "{text}");
    let action = picker.handle(key(KeyCode::Enter), &[], &layout, Path::new("/"));
    let Action::Done(Outcome::NewChat { dir }) = action else {
        panic!("{action:?}");
    };
    assert_eq!(dir, start.to_string_lossy());
}
