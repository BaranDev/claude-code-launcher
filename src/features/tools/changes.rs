use std::path::Path;
use std::process::{Command, Stdio};

use super::list_screen::Stage;
use super::menu::ToolsEnd;
use super::text_view::{LineKind, TextView, ViewLine, run_text_view, wrap_into};
use crate::chats::Chat;

fn run_git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "core.quotePath=false",
            "-c",
            "core.fsmonitor=false",
            "-C",
        ])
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

fn name_diffed_file(header: &str) -> &str {
    header
        .rsplit_once(" b/")
        .map_or(header, |(_, name)| name.trim_end_matches('"'))
}

fn describe_place(hunk: &str) -> String {
    let line = hunk
        .split_once('+')
        .and_then(|(_, rest)| rest.split([',', ' ']).next())
        .unwrap_or("1");
    format!("around line {line}")
}

fn describe_file_header(line: &str) -> Option<&'static str> {
    [
        ("deleted file", "this file was deleted"),
        ("new file", "this file is new"),
        ("rename from", "this file has a new name"),
        ("Binary files", "not a text file"),
    ]
    .iter()
    .find(|(start, _)| line.starts_with(start))
    .map(|(_, note)| *note)
}

pub fn build_change_lines(new_files: &str, diff: &str, width: usize) -> Vec<ViewLine> {
    let mut lines = Vec::new();
    if !new_files.trim().is_empty() {
        wrap_into(&mut lines, LineKind::File, "New files", width);
        for file in new_files.lines() {
            wrap_into(&mut lines, LineKind::Added, &format!("+ {file}"), width);
        }
        wrap_into(&mut lines, LineKind::Text, " ", width);
    }
    let mut is_in_header = true;
    for line in diff.lines() {
        if let Some(header) = line.strip_prefix("diff ") {
            is_in_header = true;
            let gap = if lines.is_empty() { "" } else { " " };
            wrap_into(&mut lines, LineKind::Text, gap, width);
            wrap_into(&mut lines, LineKind::File, name_diffed_file(header), width);
            continue;
        }
        if line.starts_with("@@") {
            is_in_header = false;
            wrap_into(&mut lines, LineKind::Note, &describe_place(line), width);
            continue;
        }
        if is_in_header {
            let note = describe_file_header(line).unwrap_or_default();
            wrap_into(&mut lines, LineKind::Note, note, width);
            continue;
        }
        let kind = match line.as_bytes().first() {
            Some(b'+') => LineKind::Added,
            Some(b'-') => LineKind::Removed,
            Some(b'\\') => continue,
            _ => LineKind::Text,
        };
        wrap_into(&mut lines, kind, line, width);
    }
    lines
}

pub fn show_changes(stage: &mut Stage, chat: &Chat) -> ToolsEnd {
    let dir = Path::new(&chat.dir);
    let Some(new_files) = run_git(dir, &["ls-files", "--others", "--exclude-standard"]) else {
        return ToolsEnd::Problem("this folder has no git history to compare with".to_string());
    };
    let diff = run_git(
        dir,
        &[
            "diff",
            "HEAD",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
        ],
    )
    .or_else(|| {
        run_git(
            dir,
            &["diff", "--no-color", "--no-ext-diff", "--no-textconv"],
        )
    })
    .unwrap_or_default();
    if new_files.trim().is_empty() && diff.trim().is_empty() {
        return ToolsEnd::Notice("Nothing changed since the last commit.".to_string());
    }
    let view = TextView {
        title: format!("{} › What changed", chat.title),
        about: format!(
            "{} since the last commit. Lines with + are new, - are gone.",
            chat.leaf
        ),
        jump_name: "file",
        widest: 120,
        source: &|width, _| build_change_lines(&new_files, &diff, width),
        has_files: false,
        start_word: None,
        start_line: &|_| 0,
        enter_label: "",
        keys: Vec::new(),
    };
    run_text_view(stage, &view);
    ToolsEnd::Closed
}
