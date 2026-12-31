use std::thread;
use std::time::{Duration, Instant};

use super::sessions::ClaudeSession;
use super::tab::ChatTab;

fn wait_until(limit: Duration, mut is_ready: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if is_ready() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    is_ready()
}

pub fn is_command_ready(screen: &[String]) -> bool {
    let is_typed_alone = screen.iter().any(|row| {
        let row = row.trim().trim_matches(['│', '|']).trim();
        row.trim_start_matches(['❯', '>']).trim() == "/bg" && row != "/bg"
    });
    let is_suggested = screen.iter().any(|row| {
        row.trim()
            .trim_start_matches(['❯', '>'])
            .trim()
            .starts_with("/background")
    });
    is_typed_alone && is_suggested
}

fn has_receipt(screen: &[String]) -> bool {
    screen
        .iter()
        .any(|row| row.trim_start().starts_with("backgrounded"))
}

pub fn explain_blocked_move(
    process_id: Option<u32>,
    sessions: Option<&[ClaudeSession]>,
) -> Option<&'static str> {
    let session = sessions.and_then(|sessions| {
        sessions
            .iter()
            .find(|session| process_id.is_some() && session.process_id == process_id)
    });
    match session {
        None => Some("Claude did not say what it is doing"),
        Some(session) if session.status == "waiting" => Some("it is waiting for your answer"),
        Some(_) => None,
    }
}

fn type_move_command(tab: &ChatTab) -> bool {
    tab.send(b"/bg");
    wait_until(Duration::from_secs(3), || {
        is_command_ready(&tab.read_screen_text())
    })
}

fn erase_move_command(tab: &ChatTab) {
    tab.send(b"\x7f\x7f\x7f");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBox {
    Empty,
    HasText,
    Missing,
}

pub fn read_message_box(tab: &ChatTab) -> MessageBox {
    let is_empty = type_move_command(tab);
    let is_typed = tab.read_screen_text().iter().any(|row| row.contains("/bg"));
    erase_move_command(tab);
    match (is_empty, is_typed) {
        (true, _) => MessageBox::Empty,
        (false, true) => MessageBox::HasText,
        (false, false) => MessageBox::Missing,
    }
}

pub fn move_to_background(
    tab: &mut ChatTab,
    sessions: Option<&[ClaudeSession]>,
) -> Result<(), &'static str> {
    if let Some(reason) = explain_blocked_move(tab.find_process_id(), sessions) {
        return Err(reason);
    }
    if !type_move_command(tab) {
        erase_move_command(tab);
        return Err("its message box was not empty");
    }
    tab.send(b"\r");
    let has_ended = wait_until(Duration::from_secs(20), || {
        tab.note_exit();
        tab.exit.is_some()
    });
    thread::sleep(Duration::from_millis(100));
    match has_ended && has_receipt(&tab.read_screen_text()) {
        true => Ok(()),
        false => Err("Claude did not move it"),
    }
}
