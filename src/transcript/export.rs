use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::reader::{Message, Role, ToolUse};

pub fn build_markdown(title: &str, dir: &str, messages: &[Message]) -> String {
    let heading = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut markdown = format!("# {heading}\n\nFolder `{dir}`\n");
    let mut last_role = None;
    for message in messages {
        if last_role != Some(message.role) {
            markdown.push_str(&format_heading(message));
            last_role = Some(message.role);
        }
        push_body(&mut markdown, message);
    }
    markdown
}

fn format_heading(message: &Message) -> String {
    let name = match message.role {
        Role::You => "You",
        Role::Claude => "Claude",
    };
    let Some(time) = message.at_ms.and_then(format_local_time) else {
        return format!("\n## {name}\n");
    };
    format!("\n## {name}\n\n_{time}_\n")
}

fn format_local_time(at_ms: i64) -> Option<String> {
    let time = Timestamp::from_millisecond(at_ms).ok()?;
    let zoned = time.to_zoned(TimeZone::system());
    Some(zoned.strftime("%Y-%m-%d %H:%M").to_string())
}

fn push_body(markdown: &mut String, message: &Message) {
    if !message.text.is_empty() {
        markdown.push('\n');
        markdown.push_str(&message.text);
        markdown.push('\n');
    }
    if message.tools.is_empty() {
        return;
    }
    markdown.push('\n');
    for tool in &message.tools {
        markdown.push_str(&format_tool(tool));
    }
}

fn format_tool(tool: &ToolUse) -> String {
    let Some(target) = &tool.target else {
        return format!("- {}\n", tool.name);
    };
    format!("- {} `{}`\n", tool.name, target.replace('`', "'"))
}

pub fn write_markdown(target_dir: &Path, title: &str, markdown: &str) -> Result<PathBuf, String> {
    let fail = |error: std::io::Error| {
        format!(
            "Could not save the file in {}. Check the folder and try again. {error}",
            target_dir.display()
        )
    };
    fs::create_dir_all(target_dir).map_err(fail)?;
    let stem = make_file_stem(title);
    for number in 1..1000 {
        let name = match number {
            1 => format!("{stem}.md"),
            _ => format!("{stem} {number}.md"),
        };
        let path = target_dir.join(name);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(fail(error)),
        };
        file.write_all(markdown.as_bytes()).map_err(fail)?;
        return Ok(path);
    }
    Err("There are too many files with this name. Move some and try again.".to_string())
}

fn make_file_stem(title: &str) -> String {
    let safe: String = title
        .chars()
        .map(|letter| match letter {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            _ if letter.is_control() => ' ',
            _ => letter,
        })
        .collect();
    let joined = safe.split_whitespace().collect::<Vec<_>>().join(" ");
    let clipped = clip_to_bytes(&joined, 120);
    let stem = clipped.trim_matches(['.', ' ']);
    if stem.is_empty() {
        return "chat".to_string();
    }
    if is_reserved_name(stem) {
        return format!("chat {stem}");
    }
    stem.to_string()
}

fn clip_to_bytes(text: &str, max_bytes: usize) -> &str {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn is_reserved_name(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or("").trim_end();
    let upper = base.to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) {
        return true;
    }
    let Some(digit) = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
    else {
        return false;
    };
    digit.len() == 1 && digit.bytes().all(|byte| byte.is_ascii_digit())
}
