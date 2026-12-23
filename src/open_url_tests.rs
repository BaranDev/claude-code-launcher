use std::ffi::OsStr;
use std::path::Path;

use crate::open_url::{build_folder_command, build_open_command, build_text_editor_command};

fn last_argument(command: &std::process::Command) -> Option<String> {
    command
        .get_args()
        .last()
        .and_then(|arg| arg.to_str())
        .map(str::to_string)
}

#[test]
fn the_url_is_the_last_argument_and_nothing_runs() {
    let url = "https://example.com/page";
    let command = build_open_command(OsStr::new(url));
    assert_eq!(last_argument(&command).as_deref(), Some(url));
}

#[test]
fn a_url_with_ampersands_reaches_the_opener_whole() {
    let url = "https://example.com/new?template=bug.yml&version=1.1.3&logs=a%20b";
    let command = build_open_command(OsStr::new(url));
    assert_eq!(last_argument(&command).as_deref(), Some(url));
    assert_ne!(command.get_program(), OsStr::new("cmd"));
}

#[test]
fn the_log_file_is_the_last_argument_for_the_text_editor() {
    let path = Path::new("logs").join("launcher.log");
    let command = build_text_editor_command(&path);
    assert_eq!(last_argument(&command), path.to_str().map(str::to_string));
}

#[test]
fn the_folder_command_points_at_the_saved_file() {
    let file = Path::new("My notes").join("a chat.md");
    let command = build_folder_command(&file);
    let written = format!("{command:?}");
    let expected = match cfg!(windows) || cfg!(target_os = "macos") {
        true => "a chat.md",
        false => "My notes",
    };
    assert!(written.contains(expected), "{written}");
}
