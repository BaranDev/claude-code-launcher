use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::launch::find_claude;
use crate::profiles::find_chosen_dir;

pub fn ask_claude_quickly(search_path: &OsStr, args: &'static [&'static str]) -> Option<Output> {
    let (sender, receiver) = mpsc::channel();
    let search_path = search_path.to_owned();
    thread::spawn(move || {
        let _ = sender.send(ask_claude(&search_path, args));
    });
    receiver.recv_timeout(Duration::from_secs(4)).ok()?
}

pub fn ask_claude(search_path: &OsStr, args: &[&str]) -> Option<Output> {
    let claude = find_claude(search_path, cfg!(windows), &|path: &Path| path.is_file())?;
    let mut command = Command::new(claude);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = find_chosen_dir() {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.output().ok()
}
