use std::io::{self, BufRead, Write};

use crate::app::{find_launcher_dir, read_active_skin_name};
use crate::features::tab_status::hook::run_hook;
use crate::setup::uninstall::{Targets, remove_from_user_path, schedule_cleanup};
use crate::skin::{check_skin, new_skin};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Launch,
    Version,
    CheckSkin(Option<String>),
    NewSkin(String),
    Hook,
    Uninstall,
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

fn print_npm_hint() {
    let is_npm =
        std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().contains("node_modules"));
    if is_npm {
        println!("Now remove the npm package: npm rm -g @barandev/claude-launcher");
    }
}

fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn ask_to_remove(leftovers: &[String]) -> bool {
    println!("claude-launcher uninstall removes:");
    for line in leftovers {
        println!("  {line}");
    }
    print!("Close other launcher windows first. Remove all of this? [y/N] ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer).is_ok() && is_yes(&answer)
}

fn report_removal(targets: &Targets, busy: &[std::path::PathBuf], errors: &[String]) -> i32 {
    for error in errors {
        eprintln!("claude-launcher: {error}");
    }
    let cleanup = (!busy.is_empty()).then(|| schedule_cleanup(busy, &targets.install_dir));
    if let Some(Err(error)) = cleanup {
        eprintln!("claude-launcher: {error}");
        return 1;
    }
    if !busy.is_empty() {
        println!("The running launcher file goes away once this program exits.");
    }
    match errors.is_empty() {
        true => {
            println!("claude-launcher is uninstalled.");
            0
        }
        false => 1,
    }
}

fn run_uninstall() -> i32 {
    let Some(launcher_dir) = find_launcher_dir() else {
        eprintln!("claude-launcher: could not find your home folder");
        return 1;
    };
    let targets = Targets::detect(&launcher_dir);
    let leftovers = targets.list_leftovers();
    if leftovers.is_empty() {
        println!("Nothing to remove.");
        print_npm_hint();
        return 0;
    }
    if !ask_to_remove(&leftovers) {
        println!("Nothing removed.");
        return 1;
    }
    let removal = targets.remove_leftovers(&remove_from_user_path);
    let code = report_removal(&targets, &removal.busy, &removal.errors);
    print_npm_hint();
    code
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
        Command::Usage => {
            eprintln!(
                "usage:
  claude-launcher                    open the launcher
  claude-launcher --version          print the version
  claude-launcher skin check [name]  check a skin (default: the active skin)
  claude-launcher skin new <name>    create a skin to edit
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
    fn uninstall_takes_no_arguments() {
        assert_eq!(parse(&["uninstall"]), Command::Uninstall);
        assert_eq!(parse(&["uninstall", "x"]), Command::Usage);
    }

    #[test]
    fn only_y_or_yes_confirms() {
        for answer in ["y\n", "Y", " yes \r\n", "YES"] {
            assert!(is_yes(answer), "{answer:?}");
        }
        for answer in ["", "\n", "n", "no", "yep", "y y"] {
            assert!(!is_yes(answer), "{answer:?}");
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
