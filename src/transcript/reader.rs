use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    You,
    Claude,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolUse {
    pub name: String,
    pub target: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub role: Role,
    pub text: String,
    pub at_ms: Option<i64>,
    pub uuid: Option<String>,
    pub tools: Vec<ToolUse>,
}

pub(super) struct Part {
    message: Message,
    reply_id: Option<String>,
}

#[derive(Default)]
pub(super) struct Joiner {
    pending: Option<Part>,
}

impl Joiner {
    pub(super) fn add_part(&mut self, part: Part) -> Option<Message> {
        if part.reply_id.is_none() && is_blank(&part.message) {
            return None;
        }
        let is_same_reply = self
            .pending
            .as_ref()
            .is_some_and(|held| held.reply_id.is_some() && held.reply_id == part.reply_id);
        if !is_same_reply {
            let finished = self.take_message();
            self.pending = Some(part);
            return finished;
        }
        if let Some(held) = self.pending.as_mut() {
            join_message(&mut held.message, part.message);
        }
        None
    }

    pub(super) fn take_message(&mut self) -> Option<Message> {
        self.pending
            .take()
            .map(|part| part.message)
            .filter(|message| !is_blank(message))
    }
}

fn is_blank(message: &Message) -> bool {
    message.text.is_empty() && message.tools.is_empty()
}

fn join_message(held: &mut Message, next: Message) {
    if !held.text.is_empty() && !next.text.is_empty() {
        held.text.push_str("\n\n");
    }
    held.text.push_str(&next.text);
    held.tools.extend(next.tools);
}

pub fn read_messages(path: &Path) -> io::Result<Vec<Message>> {
    let mut messages = Vec::new();
    for_each_message(path, &mut |message| {
        messages.push(message);
        true
    })?;
    Ok(messages)
}

pub fn for_each_message(path: &Path, visit: &mut dyn FnMut(Message) -> bool) -> io::Result<()> {
    let mut joiner = Joiner::default();
    let mut is_wanted = true;
    for_each_line(path, &mut |line| {
        let finished = parse_part(line).and_then(|part| joiner.add_part(part));
        is_wanted = finished.is_none_or(&mut *visit);
        is_wanted
    })?;
    if let Some(message) = joiner.take_message().filter(|_| is_wanted) {
        visit(message);
    }
    Ok(())
}

pub fn read_chat(paths: &[&Path]) -> Vec<Message> {
    let mut seen = HashSet::new();
    let mut messages = Vec::new();
    for path in paths {
        let Ok(part) = read_messages(path) else {
            continue;
        };
        messages.extend(part.into_iter().filter(|message| {
            message
                .uuid
                .as_ref()
                .is_none_or(|uuid| seen.insert(uuid.clone()))
        }));
    }
    messages
}

pub(super) fn for_each_line(path: &Path, visit: &mut dyn FnMut(&[u8]) -> bool) -> io::Result<()> {
    let mut reader = BufReader::with_capacity(262_144, File::open(path)?);
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 || !visit(&line) {
            return Ok(());
        }
    }
}

pub(super) fn parse_part(line: &[u8]) -> Option<Part> {
    let value: Value = serde_json::from_slice(line).ok()?;
    let role = match value["type"].as_str()? {
        "user" => Role::You,
        "assistant" => Role::Claude,
        _ => return None,
    };
    let is_hidden = ["isMeta", "isSidechain", "isCompactSummary"]
        .iter()
        .any(|flag| value[*flag].as_bool() == Some(true));
    if is_hidden {
        return None;
    }
    let content = &value["message"]["content"];
    let text = join_text_blocks(content);
    let message = Message {
        role,
        text: match role {
            Role::You => remove_command_noise(&text),
            Role::Claude => text.trim().to_string(),
        },
        at_ms: value["timestamp"].as_str().and_then(parse_time_ms),
        uuid: value["uuid"].as_str().map(str::to_string),
        tools: list_tool_uses(content),
    };
    let reply_id = value["message"]["id"]
        .as_str()
        .filter(|_| role == Role::Claude)
        .map(str::to_string);
    Some(Part { message, reply_id })
}

fn parse_time_ms(text: &str) -> Option<i64> {
    let time: jiff::Timestamp = text.parse().ok()?;
    Some(time.as_millisecond())
}

fn join_text_blocks(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    let texts: Vec<&str> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    texts.join("\n\n")
}

fn list_tool_uses(content: &Value) -> Vec<ToolUse> {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| block["type"] == "tool_use")
        .filter_map(|block| {
            Some(ToolUse {
                name: block["name"].as_str()?.to_string(),
                target: find_tool_target(&block["input"]),
            })
        })
        .collect()
}

fn find_tool_target(input: &Value) -> Option<String> {
    let text = ["file_path", "notebook_path", "path", "command"]
        .iter()
        .find_map(|key| input[*key].as_str())?;
    Some(text.lines().next()?.chars().take(200).collect())
}

pub fn remove_command_noise(text: &str) -> String {
    let mut clean = text.to_string();
    for tag in [
        "command-name",
        "command-message",
        "command-args",
        "local-command-caveat",
        "local-command-stdout",
        "local-command-stderr",
        "bash-input",
        "bash-stdout",
        "bash-stderr",
        "task-notification",
        "system-reminder",
    ] {
        remove_tag_blocks(&mut clean, tag);
    }
    clean.trim().to_string()
}

fn remove_tag_blocks(text: &mut String, tag: &str) {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    while let Some(start) = text.find(&open) {
        let Some(length) = text[start..].find(&close) else {
            return;
        };
        text.replace_range(start..start + length + close.len(), "");
    }
}
