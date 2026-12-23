use std::thread;
use std::time::{Duration, Instant};

use super::list_screen::Stage;
use super::menu::ToolsEnd;
use super::text_input::ask_text;
use crate::chats::Chat;
use crate::features::chat_tabs::host::TabHost;
use crate::features::chat_tabs::report::needs_answer;
use crate::features::tab_status::hook::TabState;

pub fn can_answer(tabs: &TabHost, chat: &Chat) -> bool {
    tabs.find_tab_of(chat)
        .and_then(|id| tabs.find(id))
        .is_some_and(|tab| matches!(tab.live().state, TabState::YourTurn | TabState::Quiet))
}

fn read_message_box(screen: &[String]) -> Option<String> {
    screen
        .iter()
        .map(|row| row.trim().trim_matches(['│', '|']).trim())
        .rfind(|row| row.starts_with(['❯', '>']))
        .map(|row| row.trim_start_matches(['❯', '>']).trim().to_string())
}

pub fn is_message_box_empty(screen: &[String]) -> bool {
    read_message_box(screen).is_some_and(|text| text.is_empty())
}

pub fn has_typed_text(screen: &[String], message: &str) -> bool {
    let start: String = message.chars().take(20).collect();
    let is_short = start.len() == message.len();
    read_message_box(screen).is_some_and(|text| match is_short {
        true => text == start.trim(),
        false => text.starts_with(start.trim()),
    })
}

pub fn send_answer(stage: &mut Stage, tabs: &TabHost, chat: &Chat) -> ToolsEnd {
    let question = ["Claude gets it right away, the chat stays in the background.".to_string()];
    let Some(message) = ask_text(stage, "Send a message", &question, "") else {
        return ToolsEnd::Closed;
    };
    let Some(tab) = tabs.find_tab_of(chat).and_then(|id| tabs.find(id)) else {
        return ToolsEnd::Problem("this chat is not open any more".to_string());
    };
    if needs_answer(&tab.live().state) {
        return ToolsEnd::Problem("it asks a question, open the chat to answer".to_string());
    }
    if !is_message_box_empty(&tab.read_screen_text()) {
        return ToolsEnd::Problem(
            "its message box is not empty, open the chat to send that first".to_string(),
        );
    }
    tab.send(format!("\x1b[200~{message}\x1b[201~").as_bytes());
    let deadline = Instant::now() + Duration::from_secs(3);
    while !has_typed_text(&tab.read_screen_text(), &message) {
        if Instant::now() > deadline {
            return ToolsEnd::Problem(
                "the message was typed but not sent, open the chat to check it".to_string(),
            );
        }
        thread::sleep(Duration::from_millis(50));
    }
    if needs_answer(&tab.live().state) {
        return ToolsEnd::Problem("it just asked a question, the message was not sent".to_string());
    }
    tab.send(b"\r");
    ToolsEnd::Notice(format!("Sent to {}.", chat.title))
}
