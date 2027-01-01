use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::tests::{ctrl, key, sample_chats, truecolor, type_text, visible_text};
use super::super::{Outcome, render_picker};
use super::*;
use crate::organize::SavedChat;
use crate::skin::builtin_skin;
use crate::term::input::Input;

fn set(name: &str, saved_ms: i64, chat_ids: &[&str]) -> TabSet {
    let chats = chat_ids.iter().map(|id| SavedChat {
        folder: "/work/shop".to_string(),
        chat_id: Some(id.to_string()).filter(|id| !id.is_empty()),
        ..SavedChat::default()
    });
    TabSet {
        name: name.to_string(),
        saved_ms,
        chats: chats.collect(),
    }
}

fn open_saved_view(launcher: &Path, chats: &[Chat], sets: Vec<TabSet>) -> Picker {
    let sets = TabSets {
        sets,
        ..TabSets::default()
    };
    sets.save(launcher).unwrap();
    let mut picker = Picker::new();
    picker.is_manager = true;
    picker.launcher_dir = launcher.to_path_buf();
    picker.tab_sets = sets;
    picker.follow_tabs(true, chats);
    picker.update_hits(chats);
    picker.switch_view(PickerView::SavedTabs, chats);
    picker
}

fn shown(picker: &Picker, chats: &[Chat], size: (usize, usize)) -> String {
    let layout = picker.find_layout(size, !chats.is_empty());
    let rows = render_picker(picker, chats, &builtin_skin(), &[], &layout, &truecolor());
    let rows: Vec<String> = rows.iter().map(|row| visible_text(row)).collect();
    rows.join("\n")
}

fn press(picker: &mut Picker, chats: &[Chat], input: Input) -> Action {
    let layout = picker.find_layout((130, 40), true);
    picker.handle(input, chats, &layout, Path::new("/"))
}

fn list_names(launcher: &Path) -> Vec<String> {
    let sets = TabSets::load(launcher).sets;
    sets.into_iter().map(|set| set.name).collect()
}

#[test]
fn enter_opens_the_newest_saved_tabs() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let sets = vec![set("Old", 1, &["a"]), set("New", 2, &["a", "b"])];
    let mut picker = open_saved_view(launcher.path(), &chats, sets);
    let open = |name: &str| Action::OpenTabSet(name.to_string());
    assert_eq!(press(&mut picker, &chats, key(KeyCode::Enter)), open("New"));
    press(&mut picker, &chats, key(KeyCode::Down));
    assert_eq!(press(&mut picker, &chats, key(KeyCode::Enter)), open("Old"));
    picker.switch_view(PickerView::Chats, &chats);
    picker.selected = 1;
    picker.switch_view(PickerView::SavedTabs, &chats);
    assert_eq!(press(&mut picker, &chats, key(KeyCode::Enter)), open("New"));
}

#[test]
fn the_details_name_every_chat_of_the_set() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let mut morning = set("Morning", 1, &[&chats[0].id, &chats[2].id, "gone", ""]);
    morning.chats[0].is_side_by_side = true;
    morning.chats[1].is_side_by_side = true;
    let mut picker = open_saved_view(launcher.path(), &chats, vec![morning]);
    let note = "working".to_string();
    picker.live_notes.insert(chats[0].id.clone(), note);
    let text = shown(&picker, &chats, (130, 40));
    for expected in [
        "Saved tabs",
        "Morning   4 chats",
        " 1 │ VEE Frontend Chat  ● working",
        " 2 │ (untitled)",
        " 3   A chat that is no longer here",
        " 4   New chat in shop",
        "Open them all",
        "Remove, chats stay",
        " Ctrl+S  save tabs",
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    assert!(!text.contains("Mark as favorite"), "{text}");
}

#[test]
fn an_empty_view_says_how_to_save_tabs() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let mut picker = open_saved_view(launcher.path(), &chats, Vec::new());
    for size in [(130, 40), (100, 30), (60, 30), (40, 14)] {
        let text = shown(&picker, &chats, size);
        assert!(text.contains("Nothing saved yet"), "{size:?} {text}");
        assert!(!text.contains("open all"), "{size:?} {text}");
    }
    assert_eq!(
        press(&mut picker, &chats, key(KeyCode::Enter)),
        Action::None
    );
    assert_eq!(press(&mut picker, &chats, ctrl('s')), Action::SaveTabs);
}

#[test]
fn typing_finds_saved_tabs_by_their_name_or_a_chat_in_them() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let sets = vec![set("Shop", 1, &[&chats[0].id]), set("Other", 2, &["x"])];
    let mut picker = open_saved_view(launcher.path(), &chats, sets);
    let layout = picker.find_layout((130, 40), true);
    for (typed, wanted) in [("shop", 1), ("frontend", 1), ("zzz", 0)] {
        picker.reset_query(&chats);
        type_text(&mut picker, typed, &chats, &layout);
        assert_eq!(picker.shown_count(), wanted, "{typed}");
    }
    let text = shown(&picker, &chats, (130, 40));
    assert!(text.contains("No saved tabs have zzz"), "{text}");
}

#[test]
fn a_rename_is_stored_and_never_takes_a_used_name() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let sets = vec![set("Shop", 1, &["a"]), set("Work", 2, &["b"])];
    let mut picker = open_saved_view(launcher.path(), &chats, sets);
    let layout = picker.find_layout((130, 40), true);
    let rename = |picker: &mut Picker, name: &str| {
        press(picker, &chats, ctrl('r'));
        for _ in 0..10 {
            press(picker, &chats, key(KeyCode::Backspace));
        }
        type_text(picker, name, &chats, &layout);
        press(picker, &chats, key(KeyCode::Enter));
    };
    rename(&mut picker, "Shop");
    assert!(picker.message.take().unwrap().contains("exists already"));
    assert_eq!(list_names(launcher.path()), ["Shop", "Work"]);
    rename(&mut picker, "Evening");
    assert_eq!(list_names(launcher.path()), ["Shop", "Evening"]);
    assert_eq!(picker.find_selected_set().unwrap().name, "Evening");
}

#[test]
fn removing_asks_first_and_keeps_the_chats() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let sets = vec![set("Shop", 1, &[&chats[0].id])];
    let mut picker = open_saved_view(launcher.path(), &chats, sets);
    press(&mut picker, &chats, ctrl('x'));
    assert!(shown(&picker, &chats, (130, 40)).contains("Remove Shop?"));
    press(&mut picker, &chats, key(KeyCode::Esc));
    assert_eq!(list_names(launcher.path()), ["Shop"]);
    press(&mut picker, &chats, ctrl('x'));
    press(&mut picker, &chats, key(KeyCode::Enter));
    assert!(list_names(launcher.path()).is_empty());
    assert_eq!(picker.hits.len(), chats.len());
}

#[test]
fn the_view_is_only_there_when_tabs_can_run() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let sets = vec![set("Shop", 1, &["a"])];
    let mut picker = open_saved_view(launcher.path(), &chats, sets);
    let layout = picker.find_layout((40, 20), true);
    let last = layout.tabs.unwrap()[2];
    assert!(last.x + last.w <= 40);
    let click = Input::Click {
        col: last.x as u16,
        row: last.y as u16,
    };
    press(&mut picker, &chats, ctrl('d'));
    assert_eq!(picker.current_view(), PickerView::Chats);
    picker.handle(click, &chats, &layout, Path::new("/"));
    assert_eq!(picker.current_view(), PickerView::SavedTabs);
    picker.follow_tabs(false, &chats);
    assert_eq!(picker.current_view(), PickerView::Chats);
    assert!(!shown(&picker, &chats, (130, 40)).contains("Saved tabs"));
    assert_eq!(press(&mut picker, &chats, ctrl('s')), Action::None);
    for wanted in [PickerView::Directory, PickerView::Chats] {
        press(&mut picker, &chats, ctrl('d'));
        assert_eq!(picker.current_view(), wanted);
    }
}

#[test]
fn a_favorite_never_drops_tabs_another_window_saved() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let mut picker = open_saved_view(launcher.path(), &chats, Vec::new());
    picker.switch_view(PickerView::Chats, &chats);
    let mut stored = TabSets::load(launcher.path());
    stored.put(set("From elsewhere", 1, &["a"]));
    stored.save(launcher.path()).unwrap();
    press(&mut picker, &chats, ctrl('f'));
    assert_eq!(list_names(launcher.path()), ["From elsewhere"]);
    let leave = press(&mut picker, &chats, key(KeyCode::Esc));
    assert_eq!(leave, Action::Done(Outcome::Leave));
}

#[test]
fn a_chat_with_a_new_id_is_stored_under_it() {
    let launcher = tempfile::tempdir().unwrap();
    let mut sets = TabSets::default();
    sets.put(set("Shop", 1, &["old"]));
    sets.save(launcher.path()).unwrap();
    let renewed = Chat {
        id: "new".to_string(),
        previous_ids: vec!["old".to_string()],
        ..Chat::default()
    };
    let loaded = load_tab_sets(launcher.path(), &[renewed]);
    assert_eq!(loaded.sets[0].chats[0].chat_id.as_deref(), Some("new"));
    assert_eq!(TabSets::load(launcher.path()), loaded);
}

#[test]
fn ctrl_enter_chooses_like_enter_and_asks_to_stay_home() {
    let (launcher, chats) = (tempfile::tempdir().unwrap(), sample_chats());
    let mut picker = open_saved_view(launcher.path(), &chats, vec![set("Mine", 1, &["a"])]);
    let open = Action::OpenTabSet("Mine".to_string());
    let ctrl_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL);
    let stay_keys = [Input::Key(ctrl_enter), ctrl('j')];
    for stay_key in stay_keys {
        assert_eq!(press(&mut picker, &chats, stay_key), open);
        assert!(picker.should_stay_home);
    }
    assert!(shown(&picker, &chats, (130, 40)).contains("Open, stay here"));
    assert_eq!(press(&mut picker, &chats, key(KeyCode::Enter)), open);
    assert!(!picker.should_stay_home);
    picker.follow_tabs(false, &chats);
    for stay_key in stay_keys {
        assert_eq!(press(&mut picker, &chats, stay_key), Action::None);
        assert!(!picker.should_stay_home);
    }
    assert!(!shown(&picker, &chats, (130, 40)).contains("stay here"));
}
