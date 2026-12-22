use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAnswer {
    Background,
    Stop,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseQuestion {
    OwnChats,
    BackgroundChat,
}

fn list_close_actions(question: CloseQuestion) -> Vec<ActionGroup> {
    let (keep, stop) = match question {
        CloseQuestion::OwnChats => ("keep working in background", "stop"),
        CloseQuestion::BackgroundChat => ("leave it running", "stop it"),
    };
    vec![
        ActionGroup::new(
            "Open chats",
            vec![
                ActionItem::on_bar("b", keep),
                ActionItem::on_bar("s", stop),
                ActionItem::on_bar("esc", "cancel"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn handle_close_key(key: KeyEvent) -> Option<CloseAnswer> {
    let has_control = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('b' | 'B') if !has_control => Some(CloseAnswer::Background),
        KeyCode::Char('s' | 'S') if !has_control => Some(CloseAnswer::Stop),
        KeyCode::Esc => Some(CloseAnswer::Cancel),
        KeyCode::Char('c' | 'C') if has_control => Some(CloseAnswer::Cancel),
        _ => None,
    }
}

pub fn place_message_box(
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
    lines: &[String],
    bar: &str,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "open chats question");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    for line in lines {
        rows.push_wrapped(colors.text, "", line);
    }
    place_box(
        painter,
        colors,
        size,
        " OPEN CHATS ",
        &rows,
        Window::Offset(0),
        &Footer {
            text: bar,
            color: colors.dim,
        },
    )
}

pub fn ask_about_chats(
    session: &mut Session,
    colors: &Colors,
    painter: &Painter,
    question: CloseQuestion,
    lines: &[String],
) -> CloseAnswer {
    let groups = list_close_actions(question);
    let bar = describe_bar(&list_bar_items(&groups));
    ask_in_box(
        session,
        colors,
        painter,
        &groups,
        &|size| place_message_box(size, colors, painter, lines, &bar),
        handle_close_key,
    )
}

pub fn show_progress(session: &mut Session, colors: &Colors, painter: &Painter, line: String) {
    let placed = place_message_box(session.size(), colors, painter, &[line], "");
    session.clear();
    session.draw_block(&placed.rows, placed.left, placed.top);
}
