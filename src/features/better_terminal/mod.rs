pub mod open;

use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use self::open::{
    BetterTerminal, Start, WeakTerminal, find_better_terminal, find_weak_terminal,
    open_better_terminal,
};
use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::panel::{Footer, PlacedBox, Rows, Window, is_too_small, place_box};
use crate::features::welcome::build_backdrop;
use crate::log::log_event;
use crate::settings::{Settings, describe_save_failure};
use crate::setup::env::SetupEnv;
use crate::setup::profile::is_profile_on;
use crate::skin::{Colors, Skin};
use crate::term::session::Session;
use crate::term::{Painter, is_pseudo_console};

#[derive(Debug, PartialEq, Eq)]
pub enum TerminalEnd {
    Moved,
    Stayed(Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Move,
    Stay,
}

fn describe_place(weak: WeakTerminal) -> &'static str {
    match weak {
        WeakTerminal::Editor => "You are in the terminal of your code editor.",
        WeakTerminal::OldConsole => "You are in the old Windows console.",
        WeakTerminal::GitBash => "You are in a Git Bash window.",
        WeakTerminal::MacTerminal => "You are in the Terminal app of your Mac.",
    }
}

fn list_move_actions(name: &str) -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Terminal",
            vec![
                ActionItem::on_bar("enter", &format!("open {name}")),
                ActionItem::on_bar("esc", "stay here"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn handle_move_key(key: KeyEvent) -> Option<Answer> {
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Enter => Some(Answer::Move),
        KeyCode::Esc => Some(Answer::Stay),
        KeyCode::Char('c' | 'q') if has_ctrl => Some(Answer::Stay),
        _ => None,
    }
}

fn place_question(
    size: (usize, usize),
    weak: WeakTerminal,
    name: &str,
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(
        colors.text,
        "",
        &format!(
            "{} Some shortcuts and features may not work here, and the launcher can feel slow.",
            describe_place(weak)
        ),
    );
    rows.push_blank();
    rows.push_wrapped(
        colors.accent,
        "",
        &format!("Press Enter to close it here and open it in {name}."),
    );
    rows.push_blank();
    rows.push_wrapped(
        colors.dim,
        "",
        "If you stay, this question does not come back.",
    );
    let bar = describe_bar(&list_bar_items(&list_move_actions(name)));
    place_box(
        painter,
        colors,
        size,
        &format!("{name} works better"),
        &rows,
        Window::Offset(0),
        &Footer::with_keys(&bar),
    )
}

fn find_suggestion() -> Option<(WeakTerminal, BetterTerminal)> {
    let env = |name: &str| std::env::var(name).ok();
    let weak = find_weak_terminal(&env, cfg!(windows), is_pseudo_console())?;
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let better = find_better_terminal(std::env::consts::OS, &env, &search_path)?;
    Some((weak, better))
}

fn start_there(better: &BetterTerminal, launcher_dir: &Path) -> Result<(), String> {
    let setup = SetupEnv::detect(launcher_dir);
    let exe = setup
        .current_exe
        .as_deref()
        .ok_or("could not find the launcher program")?;
    let folder = std::env::current_dir().unwrap_or_else(|_| setup.home.clone());
    let shell = setup.find_shell();
    let start = Start {
        launcher: &setup.find_starter(exe),
        folder: &folder,
        shell: shell.as_deref(),
        has_profile: is_profile_on(&setup.find_local_app_data()),
        script: &launcher_dir.join("cache").join("open-launcher.command"),
    };
    open_better_terminal(better, &start)
}

fn remember_stay(settings: &mut Settings, launcher_dir: &Path) -> Option<String> {
    settings.terminal_tip_done = true;
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

pub fn suggest_better_terminal(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
) -> TerminalEnd {
    if settings.terminal_tip_done || is_too_small(session.size()) {
        return TerminalEnd::Stayed(None);
    }
    let Some((weak, better)) = find_suggestion() else {
        return TerminalEnd::Stayed(None);
    };
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    session.backdrop = build_backdrop(session, skin, &painter, &launcher_dir.join("cache"));
    let answer = ask_in_box(
        session,
        &skin.colors,
        &painter,
        &list_move_actions(better.name),
        &|size| place_question(size, weak, better.name, &skin.colors, &painter),
        handle_move_key,
    );
    log_event(
        launcher_dir,
        &format!("better_terminal {weak:?} {answer:?}"),
    );
    if answer == Answer::Stay {
        return TerminalEnd::Stayed(remember_stay(settings, launcher_dir));
    }
    match start_there(&better, launcher_dir) {
        Ok(()) => TerminalEnd::Moved,
        Err(problem) => TerminalEnd::Stayed(Some(problem)),
    }
}

#[cfg(test)]
mod tests;
