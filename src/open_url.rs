use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn open_url(url: &str) {
    spawn_quietly(build_open_command(OsStr::new(url)));
}

pub fn open_in_text_editor(path: &Path) {
    spawn_quietly(build_text_editor_command(path));
}

fn spawn_quietly(mut command: Command) {
    let _ = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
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
