use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use super::list_screen::{ListScreen, Stage, place_list, run_list};
use crate::features::panel::{
    Footer, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::term::input::{Input, poll_input};
use crate::text;

pub fn show_message(stage: &mut Stage, title: &str, lines: Vec<String>) {
    let screen = ListScreen {
        title,
        intro: lines,
        entries: Vec::new(),
        enter_label: "",
        keys: Vec::new(),
    };
    run_list(stage, &screen, 0);
}

pub fn draw_wait(stage: &mut Stage, title: &str, line: String) {
    let screen = ListScreen {
        title,
        intro: vec![line],
        entries: Vec::new(),
        enter_label: "",
        keys: Vec::new(),
    };
    let size = stage.session.size();
    let placed = place_list(&screen, 0, size, stage.colors, stage.painter);
    stage.session.clear();
    stage
        .session
        .draw_block(&placed.rows, placed.left, placed.top);
}

fn draw_question(stage: &mut Stage, title: &str, lines: &[String], typed: &str) {
    let size = stage.session.size();
    let (colors, painter) = (stage.colors, stage.painter);
    let placed = match is_too_small(size) {
        true => place_too_small_message(painter, colors, size.0, title),
        false => {
            let mut rows = Rows::new(painter, colors, size.0);
            for line in lines {
                rows.push_hanging(colors.text, "", line);
            }
            rows.push_blank();
            rows.mark_focus();
            let mut line = rows.start_line();
            line.push(&rows.style(colors.pointer), "> ");
            let room = line.count_free_cells().saturating_sub(1);
            line.push(
                &rows.style(colors.accent),
                &text::keep_path_end(typed, room),
            );
            line.push(&rows.style(colors.pointer), "_");
            rows.push_line(line);
            place_box(
                painter,
                colors,
                size,
                &format!(" {title} "),
                &rows,
                Window::Follow,
                &Footer {
                    text: "enter ok   esc back",
                    color: colors.dim,
                },
            )
        }
    };
    stage.session.clear();
    stage
        .session
        .draw_block(&placed.rows, placed.left, placed.top);
}

pub fn ask_text(stage: &mut Stage, title: &str, lines: &[String], first: &str) -> Option<String> {
    let mut typed = first.to_string();
    let mut needs_draw = true;
    loop {
        if needs_draw {
            draw_question(stage, title, lines, &typed);
        }
        needs_draw = true;
        let key = match poll_input(Duration::from_millis(500)) {
            Some(Input::Key(key)) => key,
            Some(Input::Resize(..)) => continue,
            _ => {
                needs_draw = false;
                continue;
            }
        };
        let has_control = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => return None,
            KeyCode::Char('c' | 'q') if has_control => return None,
            KeyCode::Enter => {
                return Some(typed.trim().to_string()).filter(|text| !text.is_empty());
            }
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Char('u') if has_control => typed.clear(),
            KeyCode::Char(letter) if !has_control => typed.push(letter),
            _ => needs_draw = false,
        }
    }
}
