use std::process::{Command, Stdio};

pub fn open_url(url: &str) {
    let _ = build_open_command(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(windows)]
pub(crate) fn build_open_command(url: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    command.args(["/c", "start", "", url]);
    command.creation_flags(0x0800_0000);
    command
}

#[cfg(target_os = "macos")]
pub(crate) fn build_open_command(url: &str) -> Command {
    let mut command = Command::new("open");
    command.arg(url);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn build_open_command(url: &str) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(url);
    command
}
