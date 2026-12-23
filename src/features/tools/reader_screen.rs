use std::path::PathBuf;

use super::list_screen::Stage;
use super::menu::{ToolsEnd, list_parts};
use super::saved_menu::ask_after_save;
use super::text_view::{LineKind, TextView, ViewEnd, ViewLine, run_text_view, wrap_into};
use crate::app::find_home_dir;
use crate::chats::Chat;
use crate::clipboard::copy_text;
use crate::features::picker::Outcome;
use crate::transcript::export::{build_markdown, write_markdown};
use crate::transcript::reader::{Message, Role, read_chat};

fn describe_time(at_ms: Option<i64>) -> String {
    at_ms
        .and_then(|at| jiff::Timestamp::from_millisecond(at).ok())
        .map(|at| {
            at.to_zoned(jiff::tz::TimeZone::system())
                .strftime("  %-d %b %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn build_chat_lines(messages: &[Message], width: usize) -> Vec<ViewLine> {
    let mut lines = Vec::new();
    for message in messages {
        let (kind, name) = match message.role {
            Role::You => (LineKind::You, "You"),
            Role::Claude => (LineKind::Claude, "Claude"),
        };
        lines.push(ViewLine {
            kind,
            text: format!("{name}{}", describe_time(message.at_ms)),
        });
        wrap_into(&mut lines, LineKind::Text, &message.text, width);
        for tool in &message.tools {
            let target = tool.target.as_deref().unwrap_or_default();
            wrap_into(
                &mut lines,
                LineKind::Note,
                &format!("  {} {target}", tool.name),
                width,
            );
        }
        lines.push(ViewLine {
            kind: LineKind::Text,
            text: String::new(),
        });
    }
    lines
}

fn count_lines_before(messages: &[Message], at_ms: Option<i64>, width: usize) -> usize {
    let index = messages
        .iter()
        .position(|message| at_ms.is_some() && message.at_ms == at_ms);
    build_chat_lines(&messages[..index.unwrap_or(0)], width).len()
}

fn find_export_dir() -> Option<PathBuf> {
    let home = find_home_dir()?;
    let documents = home.join("Documents");
    Some(match documents.is_dir() {
        true => documents,
        false => home,
    })
}

pub fn find_target_dir() -> Result<PathBuf, String> {
    find_export_dir().ok_or_else(|| "could not find your home folder".to_string())
}

fn save_chat(stage: &mut Stage, chat: &Chat, messages: &[Message]) -> ToolsEnd {
    let markdown = build_markdown(&chat.title, &chat.dir, messages);
    let saved = find_target_dir().and_then(|dir| write_markdown(&dir, &chat.title, &markdown));
    match saved {
        Ok(file) => ask_after_save(stage, &file, &markdown),
        Err(problem) => ToolsEnd::Problem(problem),
    }
}

pub fn export_chat(stage: &mut Stage, chat: &Chat) -> ToolsEnd {
    save_chat(stage, chat, &read_chat(&list_parts(chat)))
}

pub fn copy_chat(chat: &Chat) -> ToolsEnd {
    let markdown = build_markdown(&chat.title, &chat.dir, &read_chat(&list_parts(chat)));
    match copy_text(&markdown) {
        Ok(()) => ToolsEnd::Notice("The whole chat is copied, paste it anywhere".to_string()),
        Err(problem) => ToolsEnd::Problem(problem),
    }
}

pub fn read_chat_on_screen(
    stage: &mut Stage,
    chat: &Chat,
    word: Option<String>,
    at_ms: Option<i64>,
) -> ToolsEnd {
    let messages = read_chat(&list_parts(chat));
    if messages.is_empty() {
        return ToolsEnd::Problem("this chat has no messages to read".to_string());
    }
    let width = stage.session.size().0.saturating_sub(2);
    let start = count_lines_before(&messages, at_ms, width);
    let view = TextView {
        title: chat.title.clone(),
        jump_name: "message",
        source: &|width| build_chat_lines(&messages, width),
        start_word: word,
        start_line: &|_| start,
        keys: vec![('e', "export"), ('r', "resume")],
    };
    match run_text_view(stage, &view) {
        ViewEnd::Closed => ToolsEnd::Closed,
        ViewEnd::Key('r', _) => ToolsEnd::Start(Outcome::Resume {
            dir: chat.dir.clone(),
            id: chat.id.clone(),
        }),
        ViewEnd::Key(..) => save_chat(stage, chat, &messages),
    }
}
