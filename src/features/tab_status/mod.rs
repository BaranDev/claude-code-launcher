use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Feature, Support};
use crate::term::Caps;

pub mod hook;
pub mod name;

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

fn build_hooks_json(command: &str) -> Value {
    let events = [
        ("SessionStart", None),
        ("UserPromptSubmit", None),
        ("PostToolUse", Some("*")),
        ("Stop", None),
        ("Interrupt", None),
        ("StopFailure", None),
        ("PermissionRequest", Some("*")),
        ("PreToolUse", Some("AskUserQuestion")),
    ];
    let hooks: serde_json::Map<String, Value> = events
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

pub fn remove_hooks_file(launcher_dir: &Path) {
    let _ = fs::remove_file(find_hooks_file(launcher_dir));
}

pub fn refresh_hooks_file(launcher_dir: &Path, is_enabled: bool) -> Option<String> {
    let exe = std::env::current_exe().ok().filter(|_| is_enabled);
    let Some(exe) = exe else {
        remove_hooks_file(launcher_dir);
        return None;
    };
    let error = write_hooks_file(launcher_dir, &exe).err()?;
    remove_hooks_file(launcher_dir);
    Some(format!(
        "claude-launcher: tab status is off, could not write {}: {error}",
        find_hooks_file(launcher_dir).display()
    ))
}

pub struct TabStatus;

impl Feature for TabStatus {
    fn name(&self) -> &'static str {
        "Tab status"
    }

    fn notes(&self) -> Vec<String> {
        vec![
            "red ring and ! in the tab title while Claude waits for you".to_string(),
            "applies to chats started from the launcher".to_string(),
            "ctrl+o turns it off".to_string(),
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
mod tests {
    use super::*;
    use std::fs;

    fn hooks_text(launcher: &Path) -> String {
        fs::read_to_string(launcher.join("tab-hooks.json")).unwrap()
    }

    #[test]
    fn writes_hooks_file_with_quoted_forward_slash_path_and_spaces() {
        assert_eq!(
            quote_command_path("D:\\git clones\\bin\\claude-launcher.exe", true).unwrap(),
            "\"D:/git clones/bin/claude-launcher.exe\""
        );
        let launcher = tempfile::tempdir().unwrap();
        write_hooks_file(launcher.path(), Path::new("/opt/my tools/claude-launcher")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&hooks_text(launcher.path())).unwrap();
        let command = &parsed["hooks"]["Stop"][0]["hooks"][0]["command"];
        assert_eq!(command, "\"/opt/my tools/claude-launcher\" hook");
    }

    #[test]
    fn refuses_unsafe_paths() {
        for exe in ["/x/a\"b", "/x/a`b", "/x/a$b", "/x/a\\b"] {
            assert!(quote_command_path(exe, false).is_err(), "{exe}");
        }
        for exe in ["/x/a\"b", "/x/a`b", "/x/a$b"] {
            let launcher = tempfile::tempdir().unwrap();
            assert!(write_hooks_file(launcher.path(), Path::new(exe)).is_err());
            assert!(!launcher.path().join("tab-hooks.json").exists());
        }
        assert!(quote_command_path("/x/a\nb", false).is_err());
        assert!(quote_command_path("C:\\x\\a$b\\l.exe", true).is_err());
        assert!(quote_command_path("C:\\x\\l.exe", true).is_ok());
    }

    #[test]
    fn removes_file_when_off() {
        let launcher = tempfile::tempdir().unwrap();
        write_hooks_file(launcher.path(), Path::new("/opt/l")).unwrap();
        assert!(launcher.path().join("tab-hooks.json").is_file());
        remove_hooks_file(launcher.path());
        assert!(!launcher.path().join("tab-hooks.json").exists());
        remove_hooks_file(launcher.path());
    }

    #[test]
    fn hooks_file_parses_and_lists_all_events() {
        let launcher = tempfile::tempdir().unwrap();
        write_hooks_file(launcher.path(), Path::new("/opt/l")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&hooks_text(launcher.path())).unwrap();
        let hooks = parsed["hooks"].as_object().unwrap();
        let mut events: Vec<&str> = hooks.keys().map(String::as_str).collect();
        events.sort_unstable();
        assert_eq!(
            events,
            [
                "Interrupt",
                "PermissionRequest",
                "PostToolUse",
                "PreToolUse",
                "SessionStart",
                "Stop",
                "StopFailure",
                "UserPromptSubmit"
            ]
        );
        assert_eq!(hooks["PreToolUse"][0]["matcher"], "AskUserQuestion");
        assert_eq!(hooks["PermissionRequest"][0]["matcher"], "*");
        assert_eq!(hooks["PostToolUse"][0]["matcher"], "*");
        for groups in hooks.values() {
            let entry = &groups[0]["hooks"][0];
            assert_eq!(entry["type"], "command");
            assert_eq!(entry["timeout"], 5);
        }
    }
}
