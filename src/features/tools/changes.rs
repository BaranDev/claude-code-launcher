use std::path::Path;
use std::process::{Command, Stdio};

use super::list_screen::Stage;
use super::menu::ToolsEnd;
use super::text_view::{LineKind, TextView, ViewLine, run_text_view, wrap_into};
use crate::chats::Chat;

fn run_git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn pick_kind(line: &str) -> LineKind {
    match line.as_bytes() {
        [b'd', b'i', b'f', b'f', b' ', ..] => LineKind::You,
        [b'+', b'+', b'+', ..] | [b'-', b'-', b'-', ..] | [b'i', b'n', b'd', b'e', b'x', ..] => {
            LineKind::Note
        }
        [b'@', b'@', ..] => LineKind::Claude,
        [b'+', ..] => LineKind::Added,
        [b'-', ..] => LineKind::Removed,
        _ => LineKind::Text,
    }
}

pub fn build_change_lines(new_files: &str, diff: &str, width: usize) -> Vec<ViewLine> {
    let mut lines = Vec::new();
    if !new_files.trim().is_empty() {
        wrap_into(&mut lines, LineKind::You, "New files", width);
        for file in new_files.lines() {
            wrap_into(&mut lines, LineKind::Added, &format!("+ {file}"), width);
        }
        wrap_into(&mut lines, LineKind::Text, " ", width);
    }
    for line in diff.lines() {
        wrap_into(&mut lines, pick_kind(line), line, width);
    }
    lines
}

pub fn show_changes(stage: &mut Stage, chat: &Chat) -> ToolsEnd {
    let dir = Path::new(&chat.dir);
    let Some(new_files) = run_git(dir, &["ls-files", "--others", "--exclude-standard"]) else {
        return ToolsEnd::Problem("this folder has no git history to compare with".to_string());
    };
    let diff = run_git(dir, &["diff", "HEAD", "--no-color", "--no-ext-diff"])
        .or_else(|| run_git(dir, &["diff", "--no-color", "--no-ext-diff"]))
        .unwrap_or_default();
    if new_files.trim().is_empty() && diff.trim().is_empty() {
        return ToolsEnd::Notice("Nothing changed since the last commit.".to_string());
    }
    let view = TextView {
        title: format!("Changes in {}", chat.leaf),
        source: &|width| build_change_lines(&new_files, &diff, width),
        start_word: None,
        start_line: &|_| 0,
        keys: Vec::new(),
    };
    run_text_view(stage, &view);
    ToolsEnd::Closed
}
