use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::open_url::open_url;
use crate::settings::{Settings, describe_save_failure};
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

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
    let bar = describe_bar(&list_bar_items(&list_star_actions()));
    let footer = Footer {
        text: &bar,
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

pub fn list_star_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Thank you",
            vec![
                ActionItem::on_bar("enter", "open GitHub"),
                ActionItem::on_bar("esc", "close"),
                ActionItem::new("ctrl+c", "close"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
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
    let mut actions = ActionsBox::default();
    loop {
        if needs_draw {
            let placed = place_star_box(session.size(), colors, painter);
            session.clear();
            session.draw_block(&placed.rows, placed.left, placed.top);
            let groups = list_star_actions();
            draw_actions_box(session, &actions, &groups, session.size(), colors, painter);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_star_actions();
        if let Some(actions_step) = actions.take_input(&received, &groups, session.size().1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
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
        open_url("https://github.com/BaranDev/claude-code-launcher");
    }
    mark_star_prompt_done(settings);
    save_star_state(settings, launcher_dir)
}

#[cfg(test)]
mod tests;
