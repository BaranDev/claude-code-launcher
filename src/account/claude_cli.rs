use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::app::find_home_dir;
use crate::launch::find_claude;
use crate::profiles::find_chosen_dir;

pub fn ask_claude_quickly(search_path: &OsStr, args: &[&str]) -> Option<Output> {
    ask_claude_within(Duration::from_secs(4), find_chosen_dir(), search_path, args)
}

pub fn ask_claude_within(
    limit: Duration,
    config_dir: Option<PathBuf>,
    search_path: &OsStr,
    args: &[&str],
) -> Option<Output> {
    let (sender, receiver) = mpsc::channel();
    let search_path = search_path.to_owned();
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    thread::spawn(move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let _ = sender.send(ask_claude_in(config_dir, &search_path, &args));
    });
    receiver.recv_timeout(limit).ok()?
}

pub fn ask_claude(search_path: &OsStr, args: &[&str]) -> Option<Output> {
    ask_claude_in(find_chosen_dir(), search_path, args)
}

pub fn ask_claude_in(
    config_dir: Option<PathBuf>,
    search_path: &OsStr,
    args: &[&str],
) -> Option<Output> {
    let claude = find_claude(search_path, cfg!(windows), &|path: &Path| path.is_file())?;
    let mut command = Command::new(claude);
    command.args(args).stdin(Stdio::null());
    if let Some(home) = find_home_dir().filter(|home| home.is_dir()) {
        command.current_dir(home);
    }
    if let Some(dir) = config_dir {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.output().ok()
}
