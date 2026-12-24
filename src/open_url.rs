use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn open_url(url: &str) {
    let _ = spawn_quietly(build_open_command(OsStr::new(url)));
}

pub fn open_in_text_editor(path: &Path) -> Result<(), String> {
    spawn_quietly(build_text_editor_command(path))
}

pub fn show_in_folder(file: &Path) -> Result<(), String> {
    spawn_quietly(build_folder_command(file))
}

pub(crate) fn spawn_quietly(mut command: Command) -> Result<(), String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            let program = command.get_program().to_string_lossy();
            format!("{program} could not start, {error}")
        })
}

#[cfg(windows)]
pub(crate) fn build_folder_command(file: &Path) -> Command {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("explorer");
    command.raw_arg(format!("/select,\"{}\"", file.display()));
    command
}

#[cfg(target_os = "macos")]
pub(crate) fn build_folder_command(file: &Path) -> Command {
    let mut command = Command::new("open");
    command.arg("-R").arg(file);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn build_folder_command(file: &Path) -> Command {
    build_open_command(file.parent().unwrap_or(file).as_os_str())
}

#[cfg(windows)]
pub(crate) fn build_open_command(target: &OsStr) -> Command {
    let mut command = Command::new("rundll32");
    command.arg("url.dll,FileProtocolHandler").arg(target);
    command
}

#[cfg(target_os = "macos")]
pub(crate) fn build_open_command(target: &OsStr) -> Command {
    let mut command = Command::new("open");
    command.arg(target);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn build_open_command(target: &OsStr) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(target);
    command
}

#[cfg(target_os = "macos")]
pub(crate) fn build_text_editor_command(path: &Path) -> Command {
    let mut command = Command::new("open");
    command.arg("-t").arg(path);
    command
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn build_text_editor_command(path: &Path) -> Command {
    build_open_command(path.as_os_str())
}
