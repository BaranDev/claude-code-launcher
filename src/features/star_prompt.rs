use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::settings::{Settings, describe_save_failure};
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

const STAR_PAGE_URL: &str = "https://github.com/BaranDev/claude-code-launcher";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarAnswer {
    OpenPage,
    Close,
}

pub fn count_boot(settings: &mut Settings) -> bool {
    if settings.star_prompt_done {
        return false;
    }
    settings.boot_count = settings.boot_count.saturating_add(1);
    settings.boot_count == 5
}

pub fn mark_star_prompt_done(settings: &mut Settings) {
    settings.star_prompt_done = true;
    settings.boot_count = 0;
}

fn build_signature(painter: &Painter) -> String {
    match painter.is_unicode() {
        true => "- \u{2897}\u{28f6}\u{287a}Barandev".to_string(),
        false => "- Barandev".to_string(),
    }
}

pub fn place_star_box(size: (usize, usize), colors: &Colors, painter: &Painter) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "GitHub star prompt");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(
        colors.text,
        "",
        "Thanks for using Claude Launcher. I hope it makes getting back into your chats a little easier every day.",
    );
    rows.push_blank();
    rows.push_wrapped(
        colors.text,
        "",
        "If it does, a star on GitHub helps other people find it.",
    );
    rows.push_blank();
    rows.push_text(colors.accent, &build_signature(painter));
    let footer = Footer {
        text: "enter open GitHub   esc close",
        color: colors.dim,
    };
    place_box(
        painter,
        colors,
        size,
        " THANK YOU ",
        &rows,
        Window::Offset(0),
        &footer,
    )
}

pub fn handle_star_key(key: KeyEvent) -> Option<StarAnswer> {
    match (key.code, key.modifiers.contains(KeyModifiers::CONTROL)) {
        (KeyCode::Enter, _) => Some(StarAnswer::OpenPage),
        (KeyCode::Esc, _) | (KeyCode::Char('c'), true) => Some(StarAnswer::Close),
        _ => None,
    }
}

pub fn run_star_prompt(session: &mut Session, colors: &Colors, painter: &Painter) -> StarAnswer {
    let mut needs_draw = true;
    loop {
        if needs_draw {
            let placed = place_star_box(session.size(), colors, painter);
            session.clear();
            session.draw_block(&placed.rows, placed.left, placed.top);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let answer = match received {
            Input::Key(key) => handle_star_key(key),
            Input::Resize(..) => {
                needs_draw = true;
                None
            }
            Input::Wheel(_) | Input::Click { .. } => None,
        };
        if let Some(answer) = answer {
            return answer;
        }
    }
}

#[cfg(windows)]
fn build_open_command() -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    command.args(["/c", "start", "", STAR_PAGE_URL]);
    command.creation_flags(0x0800_0000);
    command
}

#[cfg(target_os = "macos")]
fn build_open_command() -> Command {
    let mut command = Command::new("open");
    command.arg(STAR_PAGE_URL);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
fn build_open_command() -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(STAR_PAGE_URL);
    command
}

pub fn open_star_page() {
    let _ = build_open_command()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn save_star_state(settings: &Settings, launcher_dir: &Path) -> Option<String> {
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

pub fn show_star_prompt_once(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
) -> Option<String> {
    if settings.star_prompt_done {
        return None;
    }
    if !count_boot(settings) {
        return save_star_state(settings, launcher_dir);
    }
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let answer = run_star_prompt(session, &skin.colors, &painter);
    if answer == StarAnswer::OpenPage {
        open_star_page();
    }
    mark_star_prompt_done(settings);
    save_star_state(settings, launcher_dir)
}
