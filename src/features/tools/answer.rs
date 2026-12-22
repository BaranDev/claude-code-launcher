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

pub fn is_message_box_empty(screen: &[String]) -> bool {
    let boxes: Vec<&str> = screen
        .iter()
        .map(|row| row.trim().trim_matches(['│', '|']).trim())
        .filter(|row| row.starts_with(['❯', '>']))
        .collect();
    boxes
        .last()
        .is_some_and(|row| row.trim_start_matches(['❯', '>']).trim().is_empty())
}

pub fn has_typed_text(screen: &[String], message: &str) -> bool {
    let start: String = message.chars().take(20).collect();
    screen
        .iter()
        .any(|row| row.trim().starts_with(['❯', '>', '│', '|']) && row.contains(start.trim()))
}

pub fn send_answer(stage: &mut Stage, tabs: &TabHost, chat: &Chat) -> ToolsEnd {
    let question = [format!("Message for {}", chat.title)];
    let Some(message) = ask_text(stage, "SEND A MESSAGE", &question, "") else {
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
    tab.send(b"\r");
    ToolsEnd::Notice(format!("Sent to {}.", chat.title))
}
