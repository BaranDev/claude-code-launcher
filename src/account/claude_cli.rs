use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::launch::find_claude;

pub fn ask_claude(search_path: &OsStr, args: &[&str]) -> Option<Output> {
    let claude = find_claude(search_path, cfg!(windows), &|path: &Path| path.is_file())?;
    let mut command = Command::new(claude);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.output().ok()
}
