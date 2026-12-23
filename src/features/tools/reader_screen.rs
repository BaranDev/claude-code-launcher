use std::collections::BTreeSet;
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
use crate::transcript::reader::{Message, Role, ToolUse, read_chat};

const EDITING_TOOLS: [&str; 4] = ["Edit", "MultiEdit", "Write", "NotebookEdit"];

fn format_time(at_ms: Option<i64>, pattern: &str) -> String {
    at_ms
        .and_then(|at| jiff::Timestamp::from_millisecond(at).ok())
        .map(|at| at.to_zoned(jiff::tz::TimeZone::system()))
        .map(|at| at.strftime(pattern).to_string())
        .unwrap_or_default()
}

fn count_words(count: usize, one: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{count} {one}s"),
    }
}

pub fn describe_steps(tools: &[ToolUse]) -> String {
    let (edits, others): (Vec<&ToolUse>, Vec<&ToolUse>) = tools
        .iter()
        .partition(|tool| EDITING_TOOLS.contains(&tool.name.as_str()));
    let files: BTreeSet<_> = edits.iter().map(|tool| &tool.target).collect();
    match (files.len(), others.len()) {
        (0, steps) => count_words(steps, "step"),
        (files, 0) => format!("changed {}", count_words(files, "file")),
        (files, steps) => format!(
            "changed {}, {}",
            count_words(files, "file"),
            count_words(steps, "other step")
        ),
    }
}

fn push_answer(lines: &mut Vec<ViewLine>, answer: &str, width: usize) {
    let mut is_code = false;
    for line in answer.lines() {
        if line.trim_start().starts_with("```") {
            is_code = !is_code;
            continue;
        }
        let heading = line.trim_start_matches('#');
        let is_heading = heading.len() < line.len() && heading.starts_with(' ');
        let (kind, text) = match (is_code, is_heading) {
            (true, _) => (LineKind::Code, format!("  {line}")),
            (false, true) => (LineKind::Heading, heading.trim().replace("**", "")),
            (false, false) => (LineKind::Text, line.replace("**", "")),
        };
        match text.is_empty() {
            true => lines.push(ViewLine::default()),
            false => wrap_into(lines, kind, &text, width),
        }
    }
}

fn push_steps(lines: &mut Vec<ViewLine>, tools: &mut Vec<ToolUse>, width: usize, is_open: bool) {
    let tools = std::mem::take(tools);
    if tools.is_empty() {
        return;
    }
    let steps = format!("› {}", describe_steps(&tools));
    wrap_into(lines, LineKind::Note, &steps, width);
    for tool in tools.iter().filter(|_| is_open) {
        let target = tool.target.as_deref().unwrap_or_default();
        let step = format!("  {} {target}", tool.name);
        wrap_into(lines, LineKind::Note, &step, width);
    }
}

pub fn build_chat_lines(messages: &[Message], width: usize, shows_files: bool) -> Vec<ViewLine> {
    let days: BTreeSet<String> = messages
        .iter()
        .map(|message| format_time(message.at_ms, "%F"))
        .collect();
    let pattern = match days.len() > 1 {
        true => "%-d %b %H:%M",
        false => "%H:%M",
    };
    let mut lines = Vec::new();
    for turn in messages.chunk_by(|one, next| one.role == Role::Claude && next.role == one.role) {
        let (kind, name) = match turn[0].role {
            Role::You => (LineKind::You, "You"),
            Role::Claude => (LineKind::Claude, "Claude"),
        };
        lines.push(ViewLine {
            kind,
            text: name.to_string(),
            side: match kind {
                LineKind::You => format_time(turn[0].at_ms, pattern),
                _ => String::new(),
            },
        });
        let mut tools = Vec::new();
        for message in turn {
            if !message.text.trim().is_empty() {
                push_steps(&mut lines, &mut tools, width, shows_files);
                match message.role {
                    Role::You => wrap_into(&mut lines, LineKind::YourText, &message.text, width),
                    Role::Claude => push_answer(&mut lines, &message.text, width),
                }
            }
            tools.extend(message.tools.iter().cloned());
        }
        push_steps(&mut lines, &mut tools, width, shows_files);
        lines.push(ViewLine::default());
    }
    lines
}

pub fn describe_chat(messages: &[Message]) -> String {
    let yours = messages.iter().filter(|message| message.role == Role::You);
    let count = count_words(yours.count(), "message");
    let times = messages.iter().filter_map(|message| message.at_ms);
    let (first, last) = (times.clone().min(), times.max());
    let day = format_time(first, "%-d %B");
    match day == format_time(last, "%-d %B") {
        true => format!(
            "The whole conversation. {count} from you, on {day} from {} to {}.",
            format_time(first, "%H:%M"),
            format_time(last, "%H:%M")
        ),
        false => format!(
            "The whole conversation. {count} from you, from {day} to {}.",
            format_time(last, "%-d %B")
        ),
    }
}

fn count_lines_before(messages: &[Message], at_ms: Option<i64>, width: usize) -> usize {
    let index = messages
        .iter()
        .position(|message| at_ms.is_some() && message.at_ms == at_ms);
    build_chat_lines(&messages[..index.unwrap_or(0)], width, false).len()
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
    let view = TextView {
        title: format!("Home › {}", chat.title),
        about: describe_chat(&messages),
        jump_name: "message",
        widest: 88,
        source: &|width, shows_files| build_chat_lines(&messages, width, shows_files),
        has_files: messages.iter().any(|message| !message.tools.is_empty()),
        start_word: word,
        start_line: &|width| count_lines_before(&messages, at_ms, width),
        enter_label: "continue this chat",
        keys: vec![('s', "save")],
    };
    match run_text_view(stage, &view) {
        ViewEnd::Closed => ToolsEnd::Closed,
        ViewEnd::Enter => ToolsEnd::Start(Outcome::Resume {
            dir: chat.dir.clone(),
            id: chat.id.clone(),
        }),
        ViewEnd::Key(_) => save_chat(stage, chat, &messages),
    }
}
