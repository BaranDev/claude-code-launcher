use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::chat_tabs::open::can_run_tabs;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, build_key_cap, is_too_small, place_box,
    place_too_small_message, style_key_cap,
};
use crate::log::log_event;
use crate::open_url::open_url;
use crate::settings::{Settings, describe_save_failure};
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::input::poll_input;
use crate::term::session::Session;
use crate::text;

pub const TUTORIAL_URL: &str =
    "https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroAnswer {
    OpenVideo,
    Close,
}

struct Lesson {
    key: &'static str,
    about: &'static str,
}

fn describe_mode(has_tabs: bool) -> &'static str {
    match has_tabs {
        true => {
            "Run many Claude chats in one window. When one needs you, a pop-up tells you. Click it to go there."
        }
        false => "A new Home for your chats, with undo, search and more for each one.",
    }
}

fn list_lessons(has_tabs: bool) -> Vec<Lesson> {
    let lesson = |key, about| Lesson { key, about };
    let chat_menu = lesson("ctrl+e", "undo, read, search or save a chat");
    match has_tabs {
        true => vec![
            lesson("enter", "opens a chat in its own tab"),
            lesson("alt+0", "goes Home, your chats keep working"),
            lesson("alt+1", "goes to your first chat, Alt+2 to the next"),
            lesson("f2", "puts chats side by side, closes them and more"),
            chat_menu,
        ],
        false => vec![
            lesson("enter", "opens a chat"),
            lesson("ctrl+n", "starts a new one"),
            chat_menu,
        ],
    }
}

fn push_lessons(rows: &mut Rows, painter: &Painter, colors: &Colors, lessons: &[Lesson]) {
    let measure = |lesson: &Lesson| text::width(&build_key_cap(painter, lesson.key));
    let widest = lessons.iter().map(measure).max().unwrap_or(0);
    for lesson in lessons {
        let mut line = rows.start_line();
        line.push(
            &style_key_cap(painter, colors),
            &build_key_cap(painter, lesson.key),
        );
        line.push("", &" ".repeat(widest - measure(lesson) + 2));
        line.push(&painter.fg(colors.text), lesson.about);
        rows.push_line(line);
    }
}

pub fn list_intro_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Agent manager mode",
            vec![
                ActionItem::on_bar("enter", "open video"),
                ActionItem::on_bar("esc", "close"),
                ActionItem::new("ctrl+c", "close"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

pub fn place_intro_box(
    size: (usize, usize),
    has_tabs: bool,
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "Agent manager mode page");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(colors.text, "", describe_mode(has_tabs));
    rows.push_blank();
    push_lessons(&mut rows, painter, colors, &list_lessons(has_tabs));
    rows.push_blank();
    rows.push_wrapped(
        colors.accent,
        "",
        "See it in action in a short tutorial video.",
    );
    rows.push_blank();
    rows.push_wrapped(
        colors.dim,
        "",
        "Want the classic look? Turn this off in Ctrl+O.",
    );
    let bar = describe_bar(&list_bar_items(&list_intro_actions()));
    place_box(
        painter,
        colors,
        size,
        "Introducing Agent manager mode",
        &rows,
        Window::Offset(0),
        &Footer::with_keys(&bar),
    )
}

pub fn handle_intro_key(key: KeyEvent) -> Option<IntroAnswer> {
    match (key.code, key.modifiers.contains(KeyModifiers::CONTROL)) {
        (KeyCode::Enter, _) => Some(IntroAnswer::OpenVideo),
        (KeyCode::Esc, _) | (KeyCode::Char('c'), true) => Some(IntroAnswer::Close),
        _ => None,
    }
}

pub fn should_introduce(settings: &Settings, (columns, rows): (usize, usize)) -> bool {
    settings.new_view && !settings.manager_intro_done && columns >= 60 && rows >= 24
}

fn ignore_keys_for(pause: Duration) {
    let end = Instant::now() + pause;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        poll_input(left);
    }
}

pub fn introduce_manager_once(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
) -> Option<String> {
    if !should_introduce(settings, session.size()) {
        return None;
    }
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let has_tabs = can_run_tabs(settings, &session.caps);
    let answer = ask_in_box(
        session,
        &skin.colors,
        &painter,
        &list_intro_actions(),
        &|size| place_intro_box(size, has_tabs, &skin.colors, &painter),
        handle_intro_key,
    );
    if answer == IntroAnswer::OpenVideo {
        open_url(TUTORIAL_URL);
        ignore_keys_for(Duration::from_millis(1500));
    }
    log_event(launcher_dir, &format!("manager_intro {answer:?}"));
    settings.manager_intro_done = true;
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

#[cfg(test)]
mod tests;
