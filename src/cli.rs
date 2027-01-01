use std::io::{self, Write};
use std::path::Path;

use crate::app::{find_launcher_dir, read_active_skin_name};
use crate::cli_accounts::{
    list_from_command_line, set_main_from_command_line, switch_from_command_line,
};
use crate::cli_tools::{
    pack_from_command_line, search_from_command_line, unpack_from_command_line,
};
use crate::features::tab_status::hook::{run_hook, run_only_undo_hook};
use crate::maintenance::{run_reset, run_uninstall, run_update};
use crate::skin::{
    check_skin, draw_picture, find_size_warning, new_skin, pack_skin, unpack_skin, use_skin,
};
use crate::text::remove_control_chars;
use crate::undo::trim_old_copies;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Launch,
    Version,
    CheckSkin(Option<String>),
    NewSkin(String),
    PackSkin(String, bool),
    UnpackSkin(String, bool),
    DrawPicture(String, bool),
    UseSkin(String),
    Hook,
    UndoHook,
    TrimUndo,
    PackAll(bool, String),
    Unpack(String, bool),
    Search(Vec<String>, bool),
    ListAccounts,
    SwitchAccount(Option<String>),
    SetMainAccount(String),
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
        ["skin", "pack", folder] => Command::PackSkin(folder.to_string(), false),
        ["skin", "pack", folder, "--force"] => Command::PackSkin(folder.to_string(), true),
        ["skin", "unpack", name] => Command::UnpackSkin(name.to_string(), false),
        ["skin", "unpack", name, "--force"] => Command::UnpackSkin(name.to_string(), true),
        ["skin", "draw", file] => Command::DrawPicture(file.to_string(), false),
        ["skin", "draw", file, "--force"] => Command::DrawPicture(file.to_string(), true),
        ["skin", "use", name] => Command::UseSkin(name.to_string()),
        ["hook"] => Command::Hook,
        ["hook", "undo"] => Command::UndoHook,
        ["hook", "trim"] => Command::TrimUndo,
        ["pack", file] => Command::PackAll(false, file.to_string()),
        ["pack", "--chats", file] => Command::PackAll(true, file.to_string()),
        ["unpack", "--trust", file] => Command::Unpack(file.to_string(), true),
        ["unpack", file] => Command::Unpack(file.to_string(), false),
        ["search", words @ .., "--json"] if !words.is_empty() => {
            Command::Search(words.iter().map(ToString::to_string).collect(), true)
        }
        ["search", words @ ..] if !words.is_empty() => {
            Command::Search(words.iter().map(ToString::to_string).collect(), false)
        }
        ["account"] => Command::ListAccounts,
        ["account", "switch"] => Command::SwitchAccount(None),
        ["account", "switch", name @ ..] => Command::SwitchAccount(Some(name.join(" "))),
        ["account", "main", name @ ..] if !name.is_empty() => {
            Command::SetMainAccount(name.join(" "))
        }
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

fn clean_lines(text: &str) -> String {
    let lines: Vec<_> = text.split('\n').map(remove_control_chars).collect();
    lines.join("\n")
}

fn print_result(result: Result<String, String>) -> i32 {
    match result {
        Ok(line) => {
            println!("{}", clean_lines(&line));
            0
        }
        Err(message) => {
            eprintln!("claude-launcher: {}", clean_lines(&message));
            1
        }
    }
}

fn run_with_launcher_dir(action: impl FnOnce(&Path) -> Result<String, String>) -> i32 {
    match find_launcher_dir() {
        Some(launcher_dir) => print_result(action(&launcher_dir)),
        None => print_result(Err("could not find your home folder".to_string())),
    }
}

fn run_skin_new(name: &str) -> i32 {
    run_with_launcher_dir(|launcher_dir| {
        new_skin(name, launcher_dir).map(|package| {
            format!(
                "Created {}. Edit it in Ctrl+O or run claude-launcher skin unpack {name} to edit by hand.",
                package.display()
            )
        })
    })
}

fn run_skin_pack(folder: &str, should_overwrite: bool) -> i32 {
    run_with_launcher_dir(|launcher_dir| {
        pack_skin(Path::new(folder), launcher_dir, should_overwrite).map(|package| {
            let length = std::fs::metadata(&package).map_or(0, |meta| meta.len());
            if let Some(warning) = find_size_warning(length) {
                eprintln!("{warning}");
            }
            format!("Packed {}", package.display())
        })
    })
}

fn run_skin_unpack(name: &str, should_overwrite: bool) -> i32 {
    run_with_launcher_dir(|launcher_dir| {
        unpack_skin(name, launcher_dir, should_overwrite).map(|folder| {
            format!(
                "Unpacked to {}. Edit skin.toml there, then run claude-launcher skin pack {}",
                folder.display(),
                folder.display()
            )
        })
    })
}

fn run_skin_use(name: &str) -> i32 {
    run_with_launcher_dir(|launcher_dir| {
        let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
        use_skin(name, launcher_dir, claude_dir).map(|warning| {
            let note = warning.map(|text| format!("\n{text}")).unwrap_or_default();
            format!("Now using the skin {name}.{note}")
        })
    })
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
        Command::PackSkin(folder, force) => run_skin_pack(&folder, force),
        Command::UnpackSkin(name, force) => run_skin_unpack(&name, force),
        Command::DrawPicture(file, force) => print_result(draw_picture(Path::new(&file), force)),
        Command::UseSkin(name) => run_skin_use(&name),
        Command::Hook => run_hook_command(),
        Command::UndoHook => {
            run_only_undo_hook(&mut io::stdin().lock());
            0
        }
        Command::TrimUndo => {
            find_launcher_dir()
                .iter()
                .for_each(|dir| trim_old_copies(dir));
            0
        }
        Command::PackAll(is_everything, file) => run_with_launcher_dir(|launcher_dir| {
            pack_from_command_line(launcher_dir, is_everything, &file)
        }),
        Command::Unpack(file, is_trusted) => run_with_launcher_dir(|launcher_dir| {
            unpack_from_command_line(launcher_dir, &file, is_trusted)
        }),
        Command::Search(words, is_json) => run_with_launcher_dir(|launcher_dir| {
            search_from_command_line(launcher_dir, &words, is_json)
        }),
        Command::ListAccounts => run_with_launcher_dir(list_from_command_line),
        Command::SwitchAccount(name) => run_with_launcher_dir(|launcher_dir| {
            switch_from_command_line(launcher_dir, name.as_deref())
        }),
        Command::SetMainAccount(name) => {
            run_with_launcher_dir(|launcher_dir| set_main_from_command_line(launcher_dir, &name))
        }
        Command::Uninstall => run_uninstall(),
        Command::Update => run_update(),
        Command::Reset => run_reset(),
        Command::Usage => {
            eprintln!(
                "usage:
  claude-launcher                    open the launcher
  claude-launcher --version          print the version
  claude-launcher skin check [name|folder|file]  check a skin (default: the active skin)
  claude-launcher search <words>     search inside every chat, --json for scripts
  claude-launcher pack <file>        save your Claude setup in a transfer file, --chats before the file adds every chat
  claude-launcher unpack <file>      open a transfer file, --trust before the file takes skills and hooks too
  claude-launcher skin new <name>    create a skin to edit
  claude-launcher skin pack <folder> [--force]  pack a skin folder into one file
  claude-launcher skin unpack <name> [--force]  unpack a skin file into a folder
  claude-launcher skin draw <file.txt> [--force]  turn rows of letters into a picture for a skin
  claude-launcher skin use <name>    switch to a skin
  claude-launcher account            list your Claude accounts and their limits
  claude-launcher account switch [name]  switch open launcher windows to another account
  claude-launcher account main <name>  choose the account that goes first at a limit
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
    fn skin_pack_takes_a_folder_and_an_optional_force() {
        assert_eq!(
            parse(&["skin", "pack", "x"]),
            Command::PackSkin("x".to_string(), false)
        );
        assert_eq!(
            parse(&["skin", "pack", "x", "--force"]),
            Command::PackSkin("x".to_string(), true)
        );
        assert_eq!(parse(&["skin", "pack"]), Command::Usage);
        assert_eq!(parse(&["skin", "pack", "x", "y"]), Command::Usage);
    }

    #[test]
    fn skin_unpack_and_use_take_a_name() {
        assert_eq!(
            parse(&["skin", "unpack", "x"]),
            Command::UnpackSkin("x".to_string(), false)
        );
        assert_eq!(
            parse(&["skin", "unpack", "x", "--force"]),
            Command::UnpackSkin("x".to_string(), true)
        );
        assert_eq!(
            parse(&["skin", "use", "x"]),
            Command::UseSkin("x".to_string())
        );
        assert_eq!(parse(&["skin", "use"]), Command::Usage);
    }

    #[test]
    fn hook_takes_no_arguments() {
        assert_eq!(parse(&["hook"]), Command::Hook);
        assert_eq!(parse(&["hook", "x"]), Command::Usage);
    }

    #[test]
    fn printed_text_cannot_steer_the_terminal() {
        let hostile = "a\u{1b}]0;title\u{7}\nb\u{9b}2J";
        assert_eq!(clean_lines(hostile), "a ]0;title \nb 2J");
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
