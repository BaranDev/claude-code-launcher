use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::Path;

use super::look::{ChatLook, build_chat_look};
use super::session::{
    WrapEnd, build_wrapped_command, is_wrappable_program, run_wrapped_chat, should_wrap_chat,
};
use super::theme::match_theme;
use crate::app::read_active_skin_name;
use crate::settings::Settings;
use crate::skin::load_skin;
use crate::term::{detect_caps, is_pseudo_console};

pub fn find_wrap_look(claude: &Path, launcher_dir: &Path) -> Option<ChatLook> {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let is_terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let colors = detect_caps(
        &|name| std::env::var(name).ok(),
        cfg!(windows),
        is_pseudo_console(),
    )
    .colors;
    let is_chat_skin_on = Settings::load(launcher_dir, claude_dir).chat_skin;
    if !should_wrap_chat(is_chat_skin_on, is_terminal, colors) || !is_wrappable_program(claude) {
        return None;
    }
    let (skin, _) = load_skin(&read_active_skin_name(launcher_dir), launcher_dir);
    Some(build_chat_look(&skin))
}

pub fn try_run_wrapped_chat(
    claude: &Path,
    args: &[OsString],
    dir: &Path,
    has_hooks: bool,
    launcher_dir: Option<&Path>,
) -> Option<WrapEnd> {
    let launcher_dir = launcher_dir?;
    let look = find_wrap_look(claude, launcher_dir)?;
    let args = match_theme(args.to_vec(), look.base, launcher_dir);
    let command = build_wrapped_command(claude, &args, dir, has_hooks);
    Some(run_wrapped_chat(command, look))
}
