use super::bar::BarTarget;
use super::home::HomeStep;
use super::host::TabHost;
use super::tab::{ChatStart, TabKind};
use crate::features::tab_status::hook::TabState;
use crate::skin::builtin_skin;
use crate::term::input::{BAR_ROW, Input};
use crate::term::{ColorMode, Painter};
use crossterm::event::KeyCode;
use portable_pty::CommandBuilder;

pub(super) fn open_host(folder: &std::path::Path, count: usize) -> TabHost {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let mut host = TabHost::new(folder, &builtin_skin(), painter);
    for index in 1..=count {
        let start = ChatStart {
            title: format!("chat {index}"),
            chat_id: Some(index.to_string()),
            folder: folder.to_string_lossy().into_owned(),
            is_resumed: false,
            kind: TabKind::Own,
            background_id: None,
        };
        let shell = if cfg!(windows) { "cmd.exe" } else { "sh" };
        host.open(start, CommandBuilder::new(shell)).unwrap();
    }
    host
}

fn press(code: KeyCode) -> Input {
    Input::Key(code.into())
}

fn set_state(host: &TabHost, id: u64, state: TabState) {
    let mut live = host.find(id).unwrap().live();
    live.state = state;
    live.is_seen = false;
}

#[test]
fn a_click_ends_the_menu_unless_it_is_on_a_menu_key() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 2);
    host.home_zones = vec![(0..7, BarTarget::Tab(1)), (40..50, BarTarget::Key('x'))];
    let elsewhere = [(3, BAR_ROW), (3, 12), (20, BAR_ROW)];
    for (col, row) in elsewhere {
        host.take_home_input(&press(KeyCode::F(2)));
        host.take_home_input(&Input::Click { col, row });
        let typed = host.take_home_input(&press(KeyCode::Char('x')));
        assert_eq!(typed, HomeStep::NotMine, "{col} {row}");
    }
    host.select(2);
    host.take_home_input(&press(KeyCode::F(2)));
    let clicked = host.take_home_input(&Input::Click {
        col: 42,
        row: BAR_ROW,
    });
    assert_eq!(clicked, HomeStep::AskClose(2));
}

#[test]
fn home_opens_the_chat_that_waits_even_when_it_was_seen_last() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 2);
    host.select(1);
    set_state(&host, 1, TabState::Question);
    set_state(&host, 2, TabState::YourTurn);
    host.take_home_input(&press(KeyCode::F(2)));
    host.take_home_input(&press(KeyCode::Char('n')));
    assert_eq!(host.selected, Some(1));
}

#[test]
fn asking_for_the_next_waiting_chat_visits_every_one_in_turn() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 4);
    for id in [1, 2, 4] {
        set_state(&host, id, TabState::Question);
    }
    set_state(&host, 3, TabState::YourTurn);
    host.select(1);
    for expected in [2, 4, 1, 2] {
        let next = host.find_most_urgent(false);
        assert_eq!(next, Some(expected));
        host.select(expected);
    }
}

#[test]
fn a_name_with_joined_emoji_is_as_wide_as_its_letters() {
    let folder = tempfile::tempdir().unwrap();
    let mut host = open_host(folder.path(), 1);
    host.tabs[0].start.title = "\u{26a0}\u{fe0f} fix \u{1f468}\u{200d}\u{1f4bb}".to_string();
    let name = host.view_bar(true, "", "").tabs.concat().remove(0).name;
    let letters: usize = name.chars().map(crate::text::char_width).sum();
    assert_eq!(crate::text::width(&name), letters, "{name}");
    assert!(name.contains("fix"));
}
