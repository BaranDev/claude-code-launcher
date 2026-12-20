use std::io::{self, Write};

use crate::app::{find_launcher_dir, read_active_skin_name};
use crate::features::tab_status::hook::run_hook;
use crate::maintenance::{run_reset, run_uninstall, run_update};
use crate::skin::{check_skin, new_skin};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Launch,
    Version,
    CheckSkin(Option<String>),
    NewSkin(String),
    Hook,
    Uninstall,
    Update,
    Reset,
    Usage,
}

pub fn parse_args(args: &[String]) -> Command {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => Command::Launch,
        ["--version"] => Command::Version,
        ["skin", "check"] => Command::CheckSkin(None),
        ["skin", "check", name] => Command::CheckSkin(Some(name.to_string())),
        ["skin", "new", name] => Command::NewSkin(name.to_string()),
        ["hook"] => Command::Hook,
        ["uninstall"] => Command::Uninstall,
        ["update"] => Command::Update,
        ["reset"] => Command::Reset,
        _ => Command::Usage,
    }
}

pub fn version_line() -> String {
    format!("claude-launcher {}", env!("CARGO_PKG_VERSION"))
}

fn run_skin_check(name: Option<String>) -> i32 {
    let Some(launcher_dir) = find_launcher_dir() else {
        eprintln!("claude-launcher: could not find your home folder");
        return 1;
    };
    let name = name.unwrap_or_else(|| read_active_skin_name(&launcher_dir));
    let mut stdout = io::stdout().lock();
    let exit_code = check_skin(&name, &launcher_dir, &mut stdout);
    let _ = stdout.flush();
    exit_code
}

fn run_skin_new(name: &str) -> i32 {
    let Some(launcher_dir) = find_launcher_dir() else {
        eprintln!("claude-launcher: could not find your home folder");
        return 1;
    };
    match new_skin(name, &launcher_dir) {
        Ok(folder) => {
            println!("Created {}", folder.display());
            println!("Edit skin.toml there, then run: claude-launcher skin check {name}");
            0
        }
        Err(message) => {
            eprintln!("claude-launcher: {message}");
            1
        }
    }
}

fn run_hook_command() -> i32 {
    let mut stdout = io::stdout().lock();
    if let Some(line) = run_hook(&mut io::stdin().lock()) {
        let _ = writeln!(stdout, "{line}");
    }
    let _ = stdout.flush();
    0
}

pub fn run_command(command: Command) -> i32 {
    match command {
        Command::Launch => 0,
        Command::Version => {
            println!("{}", version_line());
            0
        }
        Command::CheckSkin(name) => run_skin_check(name),
        Command::NewSkin(name) => run_skin_new(&name),
        Command::Hook => run_hook_command(),
        Command::Uninstall => run_uninstall(),
        Command::Update => run_update(),
        Command::Reset => run_reset(),
        Command::Usage => {
            eprintln!(
                "usage:
  claude-launcher                    open the launcher
  claude-launcher --version          print the version
  claude-launcher skin check [name]  check a skin (default: the active skin)
  claude-launcher skin new <name>    create a skin to edit
  claude-launcher update             update to the newest version
  claude-launcher reset              go back to the default settings
  claude-launcher uninstall          remove everything the launcher set up"
            );
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str]) -> Command {
        let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        parse_args(&args)
    }

    #[test]
    fn no_arguments_runs_the_launcher() {
        assert_eq!(parse(&[]), Command::Launch);
    }

    #[test]
    fn version_flag_prints_the_version() {
        assert_eq!(parse(&["--version"]), Command::Version);
    }

    #[test]
    fn skin_check_takes_an_optional_name() {
        assert_eq!(parse(&["skin", "check"]), Command::CheckSkin(None));
        assert_eq!(
            parse(&["skin", "check", "mine"]),
            Command::CheckSkin(Some("mine".to_string()))
        );
    }

    #[test]
    fn skin_new_needs_exactly_one_name() {
        assert_eq!(
            parse(&["skin", "new", "mine"]),
            Command::NewSkin("mine".to_string())
        );
        assert_eq!(parse(&["skin", "new"]), Command::Usage);
        assert_eq!(parse(&["skin", "new", "a", "b"]), Command::Usage);
    }

    #[test]
    fn hook_takes_no_arguments() {
        assert_eq!(parse(&["hook"]), Command::Hook);
        assert_eq!(parse(&["hook", "x"]), Command::Usage);
    }

    #[test]
    fn maintenance_commands_take_no_arguments() {
        assert_eq!(parse(&["uninstall"]), Command::Uninstall);
        assert_eq!(parse(&["update"]), Command::Update);
        assert_eq!(parse(&["reset"]), Command::Reset);
        for word in ["uninstall", "update", "reset"] {
            assert_eq!(parse(&[word, "x"]), Command::Usage, "{word}");
        }
    }

    #[test]
    fn anything_else_is_usage() {
        for words in [
            &["skin"][..],
            &["skin", "wat"],
            &["--nope"],
            &["skin", "check", "a", "b"],
        ] {
            assert_eq!(parse(words), Command::Usage, "{words:?}");
        }
    }

    #[test]
    fn version_line_names_the_crate() {
        assert_eq!(
            version_line(),
            format!("claude-launcher {}", env!("CARGO_PKG_VERSION"))
        );
    }
}
