use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crossterm::event::KeyCode;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::{ToolScene, ToolsEnd};
use super::reader_screen::read_chat_on_screen;
use super::text_input::{ask_text, draw_wait};
use crate::chats::Chat;
use crate::term::input::{Input, poll_input};
use crate::text::clip;
use crate::transcript::search::{Found, search_chats};

const TITLE: &str = "Search all chats";

fn search_with_a_way_out(stage: &mut Stage, chats: &[Chat], words: &[String]) -> Vec<Found> {
    draw_wait(
        stage,
        TITLE,
        format!(
            "Looking for {} in {} chats...",
            words.join(" "),
            chats.len()
        ),
    );
    let is_stopped = AtomicBool::new(false);
    thread::scope(|scope| {
        let search = scope.spawn(|| search_chats(chats, words, 3, &is_stopped));
        while !search.is_finished() {
            let input = poll_input(Duration::from_millis(50));
            if matches!(input, Some(Input::Key(key)) if key.code == KeyCode::Esc) {
                is_stopped.store(true, Ordering::Relaxed);
            }
        }
        search.join().unwrap_or_default()
    })
}

fn describe_found(found: &Found, chats: &[Chat]) -> ListEntry {
    let title = chats
        .get(found.chat_index)
        .map_or("", |chat| chat.title.as_str());
    let note = match found.is_changed_file {
        true => format!("changed {}", found.snippet),
        false => found.snippet.clone(),
    };
    ListEntry::new(clip(title, 24), note)
}

fn search_and_show(stage: &mut Stage, scene: &ToolScene, typed: &str) -> Option<ToolsEnd> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_string).collect();
    let found = search_with_a_way_out(stage, scene.chats, &words);
    show_found(stage, scene, &found, typed)
}

pub fn search_every_chat(stage: &mut Stage, scene: &ToolScene, first: &str) -> ToolsEnd {
    if !first.is_empty() {
        return search_and_show(stage, scene, first).unwrap_or(ToolsEnd::Closed);
    }
    let mut typed = String::new();
    loop {
        let question = [
            "Type words. Your messages, Claude's answers and changed files are searched."
                .to_string(),
        ];
        let Some(words) = ask_text(stage, TITLE, &question, &typed) else {
            return ToolsEnd::Closed;
        };
        typed = words;
        if let Some(end) = search_and_show(stage, scene, &typed) {
            return end;
        }
    }
}

fn show_found(
    stage: &mut Stage,
    scene: &ToolScene,
    found: &[Found],
    typed: &str,
) -> Option<ToolsEnd> {
    let intro = match found.len() {
        0 => format!("Nothing found for {typed}."),
        1 => format!("1 place has {typed}."),
        count => format!("{count} places have {typed}."),
    };
    let entries = found.iter().take(500);
    let screen = ListScreen {
        enter_label: "read there",
        ..ListScreen::new(
            TITLE,
            vec![intro],
            entries
                .map(|item| describe_found(item, scene.chats))
                .collect(),
        )
    };
    let mut selected = 0;
    while let ListEnd::Picked(index) = run_list(stage, &screen, selected) {
        selected = index;
        let item = &found[index];
        let word = typed.split_whitespace().next().map(str::to_string);
        let end = scene
            .chats
            .get(item.chat_index)
            .map(|chat| read_chat_on_screen(stage, chat, word, item.at_ms));
        if let Some(end) = end.filter(|end| *end != ToolsEnd::Closed) {
            return Some(end);
        }
    }
    None
}
