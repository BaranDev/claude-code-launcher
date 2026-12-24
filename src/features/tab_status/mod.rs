use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Feature, Support};
use crate::account::claude_version::is_known_to_be_current;
use crate::settings::{self, Settings};
use crate::term::Caps;

pub mod dev_build;
pub mod global;
pub mod hook;
pub mod name;

#[cfg(test)]
mod dev_build_tests;
#[cfg(test)]
mod global_tests;

pub fn find_hooks_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("tab-hooks.json")
}

pub fn quote_command_path(exe: &str, is_windows: bool) -> Result<String, String> {
    let converted = match is_windows {
        true => exe.replace('\\', "/"),
        false => exe.to_string(),
    };
    if converted.contains(['"', '`', '$', '\\']) || converted.chars().any(char::is_control) {
        return Err(
            "the launcher path has a quote, backtick, dollar sign, backslash or control character"
                .to_string(),
        );
    }
    Ok(format!("\"{converted}\""))
}

fn quote_exe(exe: &Path) -> Result<String, String> {
    let text = exe
        .to_str()
        .ok_or_else(|| "the launcher path is not plain text".to_string())?;
    quote_command_path(text, cfg!(windows))
}

fn build_group(matcher: Option<&str>, command: &str) -> Value {
    let hook = json!({ "type": "command", "command": command, "timeout": 5 });
    match matcher {
        Some(matcher) => json!({ "matcher": matcher, "hooks": [hook] }),
        None => json!({ "hooks": [hook] }),
    }
}

fn list_events(has_interrupt: bool) -> Vec<(&'static str, Option<&'static str>)> {
    let mut events = vec![
        ("SessionStart", None),
        ("UserPromptSubmit", None),
        ("PostToolUse", Some("*")),
        ("Stop", None),
        ("SessionEnd", None),
        ("StopFailure", None),
        ("PermissionRequest", Some("*")),
        ("PreToolUse", Some("AskUserQuestion")),
    ];
    if has_interrupt {
        events.push(("Interrupt", None));
    }
    events
}

pub(super) fn build_hooks_json(command: &str) -> Value {
    let hooks: serde_json::Map<String, Value> = list_events(is_known_to_be_current())
        .into_iter()
        .map(|(event, matcher)| (event.to_string(), json!([build_group(matcher, command)])))
        .collect();
    json!({ "hooks": hooks })
}

pub fn write_hooks_file(launcher_dir: &Path, exe: &Path) -> Result<(), String> {
    let quoted = quote_exe(exe)?;
    let text = serde_json::to_string_pretty(&build_hooks_json(&format!("{quoted} hook")))
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(launcher_dir).map_err(|error| error.to_string())?;
    fs::write(find_hooks_file(launcher_dir), text).map_err(|error| error.to_string())
}

pub fn write_undo_hooks(launcher_dir: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let group = json!([build_group(
        None,
        &format!("{} undo", build_hook_command(&exe)?)
    )]);
    let hooks = json!({ "hooks": { "SessionStart": group, "UserPromptSubmit": group } });
    write_own_hooks(launcher_dir, "undo-hooks.json", &hooks)
}

pub fn write_chat_tab_hooks(launcher_dir: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let hooks = build_hooks_json(&build_hook_command(&exe)?);
    write_own_hooks(launcher_dir, "chat-tab-hooks.json", &hooks)
}

fn write_own_hooks(launcher_dir: &Path, name: &str, hooks: &Value) -> Result<PathBuf, String> {
    let text = serde_json::to_string_pretty(hooks).map_err(|error| error.to_string())?;
    let file = launcher_dir.join(name);
    fs::create_dir_all(launcher_dir).map_err(|error| error.to_string())?;
    fs::write(&file, text).map_err(|error| error.to_string())?;
    Ok(file)
}

pub fn remove_hooks_file(launcher_dir: &Path) {
    let _ = fs::remove_file(find_hooks_file(launcher_dir));
}

pub fn choose_hook_exe(installed: Option<PathBuf>, current_exe: &Path) -> Option<PathBuf> {
    let is_cached = current_exe.to_string_lossy().contains("_npx");
    installed.or_else(|| (!is_cached).then(|| current_exe.to_path_buf()))
}

fn build_hook_command(exe: &Path) -> Result<String, String> {
    Ok(format!("{} hook", quote_exe(exe)?))
}

fn clear_global_hooks(settings: &mut Settings, claude_dir: &Path) -> Result<(), String> {
    global::remove_global_hooks(claude_dir, settings.added_title_env)?;
    settings.added_title_env = false;
    Ok(())
}

fn set_global_hooks(settings: &mut Settings, claude_dir: &Path, exe: &Path) -> Result<(), String> {
    let added_env = global::write_global_hooks(claude_dir, &build_hook_command(exe)?)?;
    settings.added_title_env |= added_env;
    Ok(())
}

fn write_launcher_hooks_file(launcher_dir: &Path, hook_exe: Option<&Path>) -> Result<(), String> {
    let exe = hook_exe
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "could not find the launcher program".to_string())?;
    write_hooks_file(launcher_dir, &exe).inspect_err(|_| remove_hooks_file(launcher_dir))
}

fn clear_global_hooks_quietly(
    settings: &mut Settings,
    claude_dir: &Path,
    should_report: bool,
) -> Result<(), String> {
    let cleared = clear_global_hooks(settings, claude_dir);
    match should_report {
        true => cleared,
        false => Ok(()),
    }
}

fn finish_launcher_mode(
    settings: &mut Settings,
    folders: (&Path, &Path),
    should_report_global: bool,
) -> Result<(), String> {
    let (launcher_dir, claude_dir) = folders;
    let cleared = clear_global_hooks_quietly(settings, claude_dir, should_report_global);
    if cleared.is_err() && settings.tab_status != settings::TabStatus::Launcher {
        remove_hooks_file(launcher_dir);
    }
    cleared
}

fn apply_tab_status(
    settings: &mut Settings,
    choice: settings::TabStatus,
    folders: (&Path, &Path),
    hook_exe: Option<&Path>,
    should_report_global: bool,
) -> Result<(), String> {
    let (launcher_dir, claude_dir) = folders;
    match choice {
        settings::TabStatus::Off => {
            clear_global_hooks_quietly(settings, claude_dir, should_report_global)?;
            remove_hooks_file(launcher_dir);
            Ok(())
        }
        settings::TabStatus::Launcher => {
            write_launcher_hooks_file(launcher_dir, hook_exe)?;
            finish_launcher_mode(settings, folders, should_report_global)
        }
        settings::TabStatus::Everywhere => {
            let exe = hook_exe
                .ok_or_else(|| "tab status for every chat needs the ccl command on".to_string())?;
            set_global_hooks(settings, claude_dir, exe)?;
            remove_hooks_file(launcher_dir);
            Ok(())
        }
    }
}

pub fn change_tab_status(
    settings: &mut Settings,
    choice: settings::TabStatus,
    launcher_dir: &Path,
    claude_dir: &Path,
    hook_exe: &Path,
) -> Result<(), String> {
    apply_tab_status(
        settings,
        choice,
        (launcher_dir, claude_dir),
        Some(hook_exe),
        true,
    )?;
    settings.tab_status = choice;
    Ok(())
}

fn save_changed_title_env(
    launcher_dir: &Path,
    before: bool,
    settings: &Settings,
) -> Option<String> {
    if settings.added_title_env == before {
        return None;
    }
    let error = settings.save(launcher_dir).err()?;
    Some(settings::describe_save_failure(launcher_dir, &error))
}

pub fn refresh_tab_hooks(
    settings: &mut Settings,
    launcher_dir: &Path,
    claude_dir: &Path,
    hook_exe: Option<&Path>,
) -> Option<String> {
    let before = settings.added_title_env;
    let choice = settings.tab_status;
    let is_everywhere = choice == settings::TabStatus::Everywhere;
    let applied = apply_tab_status(
        settings,
        choice,
        (launcher_dir, claude_dir),
        hook_exe,
        is_everywhere,
    );
    let save_warning = save_changed_title_env(launcher_dir, before, settings);
    let apply_warning = applied
        .err()
        .map(|error| format!("claude-launcher: tab status: {error}"));
    apply_warning.or(save_warning)
}

pub struct TabStatus;

impl Feature for TabStatus {
    fn name(&self) -> &'static str {
        "Tab status"
    }

    fn notes(&self) -> Vec<String> {
        vec![
            "red ring and ! in the tab title while Claude waits for you".to_string(),
            "launcher chats, every Claude chat or off: pick in ctrl+o".to_string(),
        ]
    }

    fn support(&self, _caps: &Caps, _size: (usize, usize)) -> Support {
        let checked = std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|exe| quote_exe(&exe));
        match checked {
            Ok(_) => Support::Full,
            Err(reason) => Support::Unavailable(format!("off, {reason}")),
        }
    }
}

#[cfg(test)]
mod tests;
