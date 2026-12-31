use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::account::sign_in::{SignIn, read_sign_in, skip_first_questions};
use crate::app::{find_home_dir, find_main_claude_dir};
use crate::features::chat_wrap::launch_wrap::find_wrap_look;
use crate::features::chat_wrap::session::{WrapEnd, build_wrapped_command, run_wrapped_chat};
use crate::features::tools::list_screen::Stage;
use crate::launch::find_claude;
use crate::log::log_event;
use crate::profiles::find_config_env;

const LOGIN_ARGS: [&str; 2] = ["auth", "login"];

fn run_in_skin(claude: &Path, home: &Path, dir: &Path, launcher_dir: &Path) -> bool {
    let Some(look) = find_wrap_look(claude, launcher_dir) else {
        return false;
    };
    let mut command = build_wrapped_command(claude, &LOGIN_ARGS.map(OsString::from), home, false);
    match find_config_env(dir) {
        Some(dir) => command.env("CLAUDE_CONFIG_DIR", dir),
        None => command.env_remove("CLAUDE_CONFIG_DIR"),
    }
    matches!(run_wrapped_chat(command, look), WrapEnd::ChildExited)
}

fn run_plain(claude: &Path, home: &Path, dir: &Path) -> Result<(), String> {
    let mut command = Command::new(claude);
    command.args(LOGIN_ARGS).current_dir(home);
    match find_config_env(dir) {
        Some(dir) => command.env("CLAUDE_CONFIG_DIR", dir),
        None => command.env_remove("CLAUDE_CONFIG_DIR"),
    };
    let status = command.status();
    status
        .map(|_| ())
        .map_err(|error| format!("could not start claude, {error}"))
}

pub fn sign_in(stage: &mut Stage, launcher_dir: &Path, dir: &Path) -> Result<SignIn, String> {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let claude = find_claude(&search_path, cfg!(windows), &|path| path.is_file())
        .ok_or_else(|| "claude was not found on this computer".to_string())?;
    let home = find_home_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    log_event(launcher_dir, "sign_in start");
    stage.session.pause();
    stage.session.write_signals(b"\x1b[?1049h\x1b[2J\x1b[H");
    let ran = match run_in_skin(&claude, &home, dir, launcher_dir) {
        true => Ok(()),
        false => run_plain(&claude, &home, dir),
    };
    stage.session.write_signals(b"\x1b[0m\x1b[?1049l");
    stage.session.resume();
    ran?;
    let found = read_sign_in(dir).filter(|found| found.is_signed_in);
    let is_main = find_main_claude_dir().is_some_and(|main| main == dir);
    if found.is_some() && !is_main {
        skip_first_questions(dir);
    }
    let event = match found {
        Some(_) => "sign_in done",
        None => "sign_in not finished",
    };
    log_event(launcher_dir, event);
    found.ok_or_else(|| "you did not finish signing in".to_string())
}
