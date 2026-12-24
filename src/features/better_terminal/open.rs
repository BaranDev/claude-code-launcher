use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::launch::find_on_path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeakTerminal {
    Editor,
    OldConsole,
    GitBash,
    MacTerminal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Opener {
    WindowsTerminal(PathBuf),
    MacApp,
    Program(PathBuf, &'static [&'static str]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BetterTerminal {
    pub name: &'static str,
    opener: Opener,
}

pub struct Start<'a> {
    pub launcher: &'a Path,
    pub folder: &'a Path,
    pub shell: Option<&'a Path>,
    pub has_profile: bool,
    pub script: &'a Path,
}

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

const LINUX_TERMINALS: [(&str, &str, &[&str]); 6] = [
    ("Ghostty", "ghostty", &["-e"]),
    ("kitty", "kitty", &[]),
    ("WezTerm", "wezterm", &["start", "--"]),
    ("Alacritty", "alacritty", &["-e"]),
    ("GNOME Terminal", "gnome-terminal", &["--"]),
    ("Konsole", "konsole", &["-e"]),
];

pub fn find_weak_terminal(
    env: Env,
    is_windows: bool,
    is_pseudo_console: bool,
) -> Option<WeakTerminal> {
    let is_set = |name| env(name).is_some_and(|value| !value.is_empty());
    if is_set("SSH_CONNECTION") || is_set("WSL_DISTRO_NAME") {
        return None;
    }
    if env("TERMINAL_EMULATOR").is_some_and(|name| name.starts_with("JetBrains")) {
        return Some(WeakTerminal::Editor);
    }
    let is_known_console = is_pseudo_console || is_set("WT_SESSION") || is_set("ConEmuPID");
    match env("TERM_PROGRAM").unwrap_or_default().as_str() {
        "vscode" | "zed" => Some(WeakTerminal::Editor),
        "mintty" => Some(WeakTerminal::GitBash),
        "Apple_Terminal" => Some(WeakTerminal::MacTerminal),
        "" if is_windows && !is_known_console => Some(WeakTerminal::OldConsole),
        _ => None,
    }
}

fn find_windows_terminal(
    search_path: &OsStr,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<BetterTerminal> {
    find_on_path(search_path, &["wt.exe"], is_file).map(|program| BetterTerminal {
        name: "Windows Terminal",
        opener: Opener::WindowsTerminal(program),
    })
}

fn find_mac_app(is_folder: &dyn Fn(&Path) -> bool) -> Option<BetterTerminal> {
    ["Ghostty", "iTerm"]
        .into_iter()
        .find(|name| is_folder(&Path::new("/Applications").join(format!("{name}.app"))))
        .map(|name| BetterTerminal {
            name,
            opener: Opener::MacApp,
        })
}

fn find_linux_terminal(
    search_path: &OsStr,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<BetterTerminal> {
    LINUX_TERMINALS
        .into_iter()
        .find_map(|(name, program, flags)| {
            let program = find_on_path(search_path, &[program], is_file)?;
            Some(BetterTerminal {
                name,
                opener: Opener::Program(program, flags),
            })
        })
}

pub fn find_better_terminal(os: &str, env: Env, search_path: &OsStr) -> Option<BetterTerminal> {
    let has_screen = env("DISPLAY").is_some() || env("WAYLAND_DISPLAY").is_some();
    match os {
        "windows" => find_windows_terminal(search_path, &|path| path.is_file()),
        "macos" => find_mac_app(&|path| path.is_dir()),
        "linux" if has_screen => find_linux_terminal(search_path, &|path| path.is_file()),
        _ => None,
    }
}

fn quote_for_powershell(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn quote_for_sh(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn list_windows_args(start: &Start) -> Vec<OsString> {
    let mut args: Vec<OsString> = match start.has_profile {
        true => vec!["-p".into(), "Claude Launcher".into()],
        false => Vec::new(),
    };
    args.extend(["-d".into(), start.folder.into()]);
    let Some(shell) = start.shell else {
        args.push(start.launcher.into());
        return args;
    };
    let line = format!(
        "& {}; if ($LASTEXITCODE -eq 10) {{ exit 0 }}",
        quote_for_powershell(start.launcher)
    );
    args.push(shell.into());
    args.extend(["-NoLogo", "-NoExit", "-Command"].map(OsString::from));
    args.push(line.into());
    args
}

fn escape_for_wt(arg: &OsStr) -> OsString {
    arg.to_string_lossy().replace(';', "\\;").into()
}

pub fn build_mac_script(start: &Start, search_path: &OsStr) -> String {
    format!(
        "#!/bin/sh\nexport PATH={}\ncd {} || exit 1\nexec {}\n",
        quote_for_sh(Path::new(search_path)),
        quote_for_sh(start.folder),
        quote_for_sh(start.launcher)
    )
}

#[cfg(unix)]
fn write_mac_script(start: &Start) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let search_path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(folder) = start.script.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(start.script, build_mac_script(start, &search_path))?;
    std::fs::set_permissions(start.script, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn write_mac_script(_start: &Start) -> io::Result<()> {
    Ok(())
}

pub fn build_open_command(terminal: &BetterTerminal, start: &Start) -> Command {
    let mut command = match &terminal.opener {
        Opener::WindowsTerminal(program) => {
            let mut command = Command::new(program);
            command.args(
                list_windows_args(start)
                    .iter()
                    .map(|arg| escape_for_wt(arg)),
            );
            command
        }
        Opener::MacApp => {
            let mut command = Command::new("open");
            command.args(["-a", terminal.name]).arg(start.script);
            command
        }
        Opener::Program(program, flags) => {
            let mut command = Command::new(program);
            command.args(*flags).arg(start.launcher);
            command
        }
    };
    for name in ["TERM_PROGRAM", "TERM_PROGRAM_VERSION", "TERMINAL_EMULATOR"] {
        command.env_remove(name);
    }
    command.current_dir(start.folder);
    command
}

#[cfg(unix)]
fn leave_this_terminal(command: &mut Command) {
    use std::os::unix::process::CommandExt;

    command.process_group(0);
}

#[cfg(not(unix))]
fn leave_this_terminal(_command: &mut Command) {}

pub fn open_better_terminal(terminal: &BetterTerminal, start: &Start) -> Result<(), String> {
    if terminal.opener == Opener::MacApp {
        write_mac_script(start)
            .map_err(|error| format!("{} could not start, {error}", terminal.name))?;
    }
    let mut command = build_open_command(terminal, start);
    leave_this_terminal(&mut command);
    crate::open_url::spawn_quietly(command)
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
