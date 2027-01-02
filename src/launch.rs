use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::app;
use crate::chats::accounts::bring_chat_here;
use crate::features::chat_wrap::launch_wrap::try_run_wrapped_chat;
use crate::features::chat_wrap::session::WrapEnd;
use crate::features::picker::Outcome;
use crate::features::tab_status::{find_hooks_file, write_undo_hooks};
use crate::log::log_event;
use crate::profiles::shared_setup::{find_plugins_env, refresh_shared_setup};
use crate::profiles::{find_chosen_dir, use_config_dir};
use crate::settings::TabStatus;
use crate::skin::skill::build_skin_chat_args;
use crate::term::session::write_to_console;
use crate::undo::UndoSettings;

static OWN_EXE: OnceLock<PathBuf> = OnceLock::new();

pub fn find_own_exe() -> io::Result<PathBuf> {
    if let Some(exe) = OWN_EXE.get() {
        return Ok(exe.clone());
    }
    let exe = std::env::current_exe()?;
    Ok(OWN_EXE.get_or_init(|| exe).clone())
}

pub fn find_lasting_exe(exe: PathBuf) -> PathBuf {
    let cellar = exe.ancestors().find(|folder| folder.ends_with("Cellar"));
    let linked = cellar
        .and_then(Path::parent)
        .zip(exe.file_name())
        .map(|(prefix, name)| prefix.join("bin").join(name));
    linked.filter(|linked| linked.is_file()).unwrap_or(exe)
}

pub fn find_on_path(
    search_path: &OsStr,
    names: &[&str],
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    std::env::split_paths(search_path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| is_file(candidate))
}

pub fn find_claude(
    search_path: &OsStr,
    is_windows: bool,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let names: &[&str] = match is_windows {
        true => &["claude.exe", "claude.cmd"],
        false => &["claude"],
    };
    find_on_path(search_path, names, is_file)
}

pub fn build_claude_args(resume_id: Option<&str>, hooks_file: Option<&Path>) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(hooks) = hooks_file {
        args.push(OsString::from("--settings"));
        args.push(hooks.as_os_str().to_owned());
    }
    if let Some(id) = resume_id {
        args.push(OsString::from("--resume"));
        args.push(OsString::from(id));
    }
    args
}

pub enum LaunchEnd {
    Left,
    Quit,
    Update(String),
    Restart,
    ClaudeExited,
    ProfileChanged,
    Failed(i32),
}

fn describe_missing_folder(dir: &str) -> Option<String> {
    (!Path::new(dir).is_dir()).then(|| format!("the chat folder {dir} no longer exists"))
}

fn prepare_skins_dir(launcher_dir: Option<&Path>) -> Result<String, String> {
    let Some(launcher_dir) = launcher_dir else {
        return Err("could not find your home folder".to_string());
    };
    let skins = launcher_dir.join("skins");
    fs::create_dir_all(&skins)
        .map_err(|error| format!("could not create {}: {error}", skins.display()))?;
    Ok(skins.to_string_lossy().into_owned())
}

fn run_plain_chat(claude: &Path, args: &[OsString], dir: &str, has_hooks: bool) -> io::Result<()> {
    let mut command = Command::new(claude);
    command.args(args).current_dir(dir);
    if cfg!(unix) {
        command.env("PWD", dir);
    }
    if let Some(dir) = find_chosen_dir() {
        if let Some(plugins) = find_plugins_env(&dir) {
            command.env("CLAUDE_CODE_PLUGIN_CACHE_DIR", plugins);
        }
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    if has_hooks {
        command.env("CLAUDE_CODE_DISABLE_TERMINAL_TITLE", "1");
    }
    command.status().map(|_| ())
}

fn log_optional_event(launcher_dir: Option<&Path>, event: &str) {
    if let Some(dir) = launcher_dir {
        log_event(dir, event);
    }
}

pub struct ChatCommand {
    pub claude: PathBuf,
    pub args: Vec<OsString>,
    pub dir: String,
}

pub struct StartProblem {
    pub code: i32,
    pub event: &'static str,
    pub message: String,
}

fn find_start(
    outcome: &Outcome,
    launcher_dir: Option<&Path>,
) -> Option<Result<(String, Option<String>), String>> {
    match outcome {
        Outcome::Attach { dir, .. } => Some(Ok((dir.clone(), None))),
        Outcome::Resume { dir, id } | Outcome::Fork { dir, id } => {
            Some(Ok((dir.clone(), Some(id.clone()))))
        }
        Outcome::NewChat { dir } | Outcome::Worktree { dir } => Some(Ok((dir.clone(), None))),
        Outcome::SkinChat => Some(prepare_skins_dir(launcher_dir).map(|skins| (skins, None))),
        _ => None,
    }
}

pub fn prepare_chat(
    outcome: &Outcome,
    launcher_dir: Option<&Path>,
    hooks_file: Option<&Path>,
) -> Option<Result<ChatCommand, StartProblem>> {
    let (dir, resume_id) = match find_start(outcome, launcher_dir)? {
        Ok(start) => start,
        Err(message) => {
            return Some(Err(StartProblem {
                code: 1,
                event: "error skins folder",
                message,
            }));
        }
    };
    if let Some(message) = describe_missing_folder(&dir) {
        return Some(Err(StartProblem {
            code: 1,
            event: "error folder missing",
            message,
        }));
    }
    let brought = launcher_dir
        .zip(resume_id.as_deref())
        .map(|(launcher_dir, id)| bring_chat_here(launcher_dir, id));
    if let Some(Err(message)) = brought {
        return Some(Err(StartProblem {
            code: 1,
            event: "error chat in two accounts",
            message,
        }));
    }
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let Some(claude) = find_claude(&search_path, cfg!(windows), &|path| path.is_file()) else {
        return Some(Err(StartProblem {
            code: 127,
            event: "error claude not found",
            message: "claude was not found on PATH. Install Claude Code: https://docs.claude.com/en/docs/claude-code/setup".to_string(),
        }));
    };
    let mut args = build_claude_args(resume_id.as_deref(), hooks_file);
    match outcome {
        Outcome::SkinChat => {
            let claude_dir = launcher_dir.and_then(Path::parent).unwrap_or(Path::new(""));
            args.extend(build_skin_chat_args(claude_dir));
        }
        Outcome::Attach { background_id, .. } => {
            args = vec![OsString::from("attach"), OsString::from(background_id)];
        }
        Outcome::Fork { .. } => args.push(OsString::from("--fork-session")),
        Outcome::Worktree { .. } => args.push(OsString::from("--worktree")),
        _ => {}
    }
    Some(Ok(ChatCommand { claude, args, dir }))
}

fn find_undo_hooks(launcher_dir: &Path, outcome: &Outcome) -> Option<PathBuf> {
    let (dir, _) = find_start(outcome, Some(launcher_dir))?.ok()?;
    let is_global = app::read_tab_status(launcher_dir) == TabStatus::Everywhere;
    let is_on = app::uses_new_view(launcher_dir)
        && UndoSettings::load(launcher_dir).is_on_for(Path::new(&dir));
    (is_on && !is_global)
        .then(|| write_undo_hooks(launcher_dir).ok())
        .flatten()
}

pub fn start_picked_chat(outcome: Outcome) -> LaunchEnd {
    if let Outcome::InProfile { dir, next } = outcome {
        let is_main = app::find_main_claude_dir().as_ref() == Some(&dir);
        refresh_shared_setup(&dir);
        use_config_dir((!is_main).then_some(dir));
        return next.map_or(LaunchEnd::ProfileChanged, |next| start_picked_chat(*next));
    }
    let launcher_dir = app::find_launcher_dir();
    let hooks_file = launcher_dir
        .as_deref()
        .map(find_hooks_file)
        .filter(|hooks| hooks.is_file());
    let undo_hooks = launcher_dir
        .as_deref()
        .filter(|_| hooks_file.is_none())
        .and_then(|dir| find_undo_hooks(dir, &outcome));
    let settings_file = hooks_file.as_deref().or(undo_hooks.as_deref());
    let prepared = prepare_chat(&outcome, launcher_dir.as_deref(), settings_file);
    let ChatCommand { claude, args, dir } = match (prepared, outcome) {
        (Some(Ok(command)), _) => command,
        (Some(Err(problem)), _) => {
            log_optional_event(launcher_dir.as_deref(), problem.event);
            eprintln!("claude-launcher: {}", problem.message);
            return LaunchEnd::Failed(problem.code);
        }
        (None, Outcome::Update { latest }) => {
            log_optional_event(launcher_dir.as_deref(), &format!("update_start {latest}"));
            return LaunchEnd::Update(latest);
        }
        (None, Outcome::Restart) => return LaunchEnd::Restart,
        (None, Outcome::Quit) => return LaunchEnd::Quit,
        (None, _) => return LaunchEnd::Left,
    };
    let is_tab_status_global = launcher_dir
        .as_deref()
        .is_some_and(|dir| app::read_tab_status(dir) == TabStatus::Everywhere);
    let has_hooks = hooks_file.is_some();
    let wrapped = try_run_wrapped_chat(
        &claude,
        &args,
        Path::new(&dir),
        has_hooks,
        launcher_dir.as_deref(),
    );
    let status = match wrapped {
        Some(WrapEnd::ChildExited) => Ok(()),
        Some(WrapEnd::StartFailed(reason)) => {
            log_optional_event(
                launcher_dir.as_deref(),
                &format!("chat_wrap_failed {reason}"),
            );
            eprintln!("claude-launcher: chat skin unavailable ({reason}), starting plain");
            run_plain_chat(&claude, &args, &dir, has_hooks)
        }
        None => run_plain_chat(&claude, &args, &dir, has_hooks),
    };
    if hooks_file.is_some() || is_tab_status_global {
        write_to_console(b"\x1b]9;4;0;0\x07\x1b]2;\x07");
    }
    match status {
        Ok(_) => LaunchEnd::ClaudeExited,
        Err(error) => {
            log_optional_event(launcher_dir.as_deref(), "error could not start claude");
            eprintln!("claude-launcher: could not start claude: {error}");
            LaunchEnd::Failed(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_homebrew_program_is_named_by_its_lasting_link() {
        let root = tempfile::tempdir().unwrap();
        let versioned = root
            .path()
            .join("Cellar/claude-code-launcher/1.2.4/bin/ccl");
        assert_eq!(find_lasting_exe(versioned.clone()), versioned);
        let link = root.path().join("bin").join("ccl");
        std::fs::create_dir(root.path().join("bin")).unwrap();
        std::fs::write(&link, "").unwrap();
        assert_eq!(find_lasting_exe(versioned), link);
        let plain = root.path().join("apps").join("ccl");
        assert_eq!(find_lasting_exe(plain.clone()), plain);
    }

    #[test]
    fn resume_with_hooks_passes_settings_first() {
        let hooks = Path::new("/h/my dir/tab-hooks.json");
        assert_eq!(
            build_claude_args(Some("abc"), Some(hooks)),
            vec![
                OsString::from("--settings"),
                hooks.into(),
                "--resume".into(),
                "abc".into()
            ]
        );
    }

    #[test]
    fn an_empty_path_entry_never_means_the_current_folder() {
        let (path, expected) = match cfg!(windows) {
            true => (";C:\\a;", "C:\\a\\claude.exe"),
            false => (":/a:", "/a/claude"),
        };
        let found = find_claude(OsStr::new(path), cfg!(windows), &|_| true);
        assert_eq!(found, Some(PathBuf::from(expected)));
    }

    #[test]
    fn a_missing_chat_folder_is_named_and_an_existing_one_is_not() {
        let existing = tempfile::tempdir().unwrap();
        let gone = existing.path().join("gone");
        let gone_text = gone.to_str().unwrap();
        assert_eq!(
            describe_missing_folder(gone_text),
            Some(format!("the chat folder {gone_text} no longer exists"))
        );
        assert_eq!(
            describe_missing_folder(existing.path().to_str().unwrap()),
            None
        );
    }

    #[test]
    fn the_skin_chat_args_follow_the_hooks_args() {
        let hooks = Path::new("/h/tab-hooks.json");
        let mut args = build_claude_args(None, Some(hooks));
        args.extend(build_skin_chat_args(Path::new("/h")));
        assert_eq!(
            args,
            vec![
                OsString::from("--settings"),
                hooks.into(),
                "-n".into(),
                "CCL Skin Creation".into(),
                "/ccl:create-ccl-skin".into()
            ]
        );
    }

    #[test]
    fn the_skin_chat_folder_is_made_under_the_launcher_folder() {
        let root = tempfile::tempdir().unwrap();
        let launcher = root.path().join("launcher");
        let skins = prepare_skins_dir(Some(&launcher)).unwrap();
        assert_eq!(Path::new(&skins), launcher.join("skins"));
        assert!(launcher.join("skins").is_dir());
        assert!(prepare_skins_dir(None).is_err());
    }

    #[test]
    fn new_chat_without_hooks_has_no_args() {
        assert!(build_claude_args(None, None).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn finds_cmd_when_no_exe() {
        let found = find_claude(OsStr::new("C:\\a;C:\\b"), true, &|p| {
            p == Path::new("C:\\b\\claude.cmd")
        });
        assert_eq!(found, Some(PathBuf::from("C:\\b\\claude.cmd")));
    }

    #[cfg(windows)]
    #[test]
    fn prefers_exe_over_cmd_in_the_same_dir() {
        let found = find_claude(OsStr::new("C:\\a"), true, &|_| true);
        assert_eq!(found, Some(PathBuf::from("C:\\a\\claude.exe")));
    }

    #[cfg(unix)]
    #[test]
    fn unix_looks_for_plain_claude() {
        let found = find_claude(OsStr::new("/x:/y"), false, &|p| p == Path::new("/y/claude"));
        assert_eq!(found, Some(PathBuf::from("/y/claude")));
    }

    #[test]
    fn missing_claude_is_none() {
        assert_eq!(find_claude(OsStr::new("/x"), false, &|_| false), None);
    }
}
