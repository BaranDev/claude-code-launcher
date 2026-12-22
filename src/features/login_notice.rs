use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

pub const LOGIN_HELP: &str =
    "Please run claude in a new terminal and log in, then run ccl or claude-launcher again.";

fn list_login_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Log in",
            vec![
                ActionItem::on_bar("enter", "ok"),
                ActionItem::new("esc", "ok"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn place_login_box(size: (usize, usize), colors: &Colors, painter: &Painter) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "login notice");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(colors.accent, "", "You are not logged in to Claude.");
    rows.push_blank();
    rows.push_wrapped(colors.text, "", LOGIN_HELP);
    let bar = describe_bar(&list_bar_items(&list_login_actions()));
    let footer = Footer {
        text: &bar,
        color: colors.dim,
    };
    place_box(
        painter,
        colors,
        size,
        " NOT LOGGED IN ",
        &rows,
        Window::Offset(0),
        &footer,
    )
}

fn handle_login_key(key: KeyEvent) -> Option<()> {
    let is_ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    (is_ctrl_c || matches!(key.code, KeyCode::Enter | KeyCode::Esc)).then_some(())
}

pub fn show_login_notice(session: &mut Session, colors: &Colors, painter: &Painter) {
    ask_in_box(
        session,
        colors,
        painter,
        &list_login_actions(),
        &|size| place_login_box(size, colors, painter),
        handle_login_key,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    #[test]
    fn the_notice_says_how_to_log_in_at_every_size() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = builtin_skin().colors;
        let wide = place_login_box((140, 30), &colors, &painter)
            .rows
            .join("\n");
        assert!(wide.contains("NOT LOGGED IN"));
        assert!(wide.contains("run claude in a new terminal"));
        for width in 1..=100 {
            for height in 1..=20 {
                assert!(
                    place_login_box((width, height), &colors, &painter)
                        .rows
                        .len()
                        <= height
                );
            }
        }
    }

    #[test]
    fn enter_escape_and_ctrl_c_close_it() {
        let press = |code, modifiers| handle_login_key(KeyEvent::new(code, modifiers));
        assert!(press(KeyCode::Enter, KeyModifiers::NONE).is_some());
        assert!(press(KeyCode::Esc, KeyModifiers::NONE).is_some());
        assert!(press(KeyCode::Char('c'), KeyModifiers::CONTROL).is_some());
        assert!(press(KeyCode::Char('c'), KeyModifiers::NONE).is_none());
    }
}
