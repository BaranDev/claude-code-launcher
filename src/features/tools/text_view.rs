use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use super::list_screen::Stage;
use super::text_input::ask_text;
use crate::color::Rgb;
use crate::skin::Colors;
use crate::term::input::{Input, poll_input};
use crate::term::{BOLD, Painter};
use crate::text::{self, fold_case};
use crate::ui::Line;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    You,
    Claude,
    Text,
    Note,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewLine {
    pub kind: LineKind,
    pub text: String,
}

pub struct TextView<'a> {
    pub title: String,
    pub jump_name: &'a str,
    pub source: &'a dyn Fn(usize) -> Vec<ViewLine>,
    pub start_word: Option<String>,
    pub start_line: &'a dyn Fn(&[ViewLine]) -> usize,
    pub keys: Vec<(char, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewEnd {
    Closed,
    Key(char, usize),
}

pub fn wrap_into(lines: &mut Vec<ViewLine>, kind: LineKind, body: &str, width: usize) {
    for source in body.lines() {
        let source = source.replace('\t', "    ");
        let parts = match text::width(&source) <= width {
            true => vec![source],
            false => text::wrap(&source, width, usize::MAX),
        };
        lines.extend(parts.into_iter().map(|text| ViewLine { kind, text }));
    }
}

fn pick_style(kind: LineKind, colors: &Colors, painter: &Painter) -> String {
    let bold = |color: Rgb| format!("{}{BOLD}", painter.fg(color));
    match kind {
        LineKind::You => bold(colors.accent),
        LineKind::Claude => bold(colors.label),
        LineKind::Text => painter.fg(colors.text),
        LineKind::Note => painter.fg(colors.dim),
        LineKind::Added => painter.fg(Rgb(120, 200, 120)),
        LineKind::Removed => painter.fg(Rgb(225, 110, 110)),
    }
}

pub fn find_next_line(
    lines: &[ViewLine],
    from: usize,
    step: isize,
    is_wanted: impl Fn(&ViewLine) -> bool,
) -> Option<usize> {
    (1..=lines.len() as isize)
        .map_while(|distance| from.checked_add_signed(step * distance))
        .take_while(|index| *index < lines.len())
        .find(|index| is_wanted(&lines[*index]))
}

fn has_word(line: &ViewLine, word: &str) -> bool {
    !word.is_empty() && fold_case(&line.text).contains(word)
}

fn draw_view(stage: &mut Stage, view: &TextView, lines: &[ViewLine], top: usize, word: &str) {
    let (width, height) = stage.session.size();
    let (colors, painter) = (stage.colors, stage.painter);
    let mut rows = Vec::with_capacity(height);
    let mut head = Line::new(painter, width);
    head.push(&format!("{}{BOLD}", painter.fg(colors.accent)), " ");
    head.push(
        &format!("{}{BOLD}", painter.fg(colors.accent)),
        &text::clip(&view.title, width.saturating_sub(12)),
    );
    let share = match lines.len().saturating_sub(height.saturating_sub(2)) {
        0 => 100,
        last => (top * 100 / last).min(100),
    };
    head.pad_to(width.saturating_sub(6));
    head.push(&painter.fg(colors.dim), &format!("{share:>3}%"));
    rows.push(head.finish());
    for offset in 0..height.saturating_sub(2) {
        let mut line = Line::new(painter, width);
        if let Some(content) = lines.get(top + offset) {
            if has_word(content, word) {
                line = line.on_background(colors.highlight_bg);
            }
            line.push("", " ");
            line.push(&pick_style(content.kind, colors, painter), &content.text);
        }
        rows.push(line.finish());
    }
    let mut foot = Line::new(painter, width);
    let keys: String = view
        .keys
        .iter()
        .map(|(letter, label)| format!("   {letter} {label}"))
        .collect();
    foot.push(
        &painter.fg(colors.dim),
        &format!(
            " up down move   n p next {}   / find{keys}   esc back",
            view.jump_name
        ),
    );
    rows.push(foot.finish());
    stage.session.draw_rows(&rows, 0);
}

pub fn run_text_view(stage: &mut Stage, view: &TextView) -> ViewEnd {
    let mut size = stage.session.size();
    let mut lines = (view.source)(size.0.saturating_sub(2));
    let mut word = fold_case(view.start_word.as_deref().unwrap_or_default());
    let mut top = (view.start_line)(&lines);
    let mut needs_draw = true;
    stage.session.clear();
    loop {
        let current = stage.session.size();
        if current != size {
            let share = top as f64 / lines.len().max(1) as f64;
            size = current;
            lines = (view.source)(size.0.saturating_sub(2));
            top = (share * lines.len() as f64) as usize;
            stage.session.clear();
            needs_draw = true;
        }
        let page = size.1.saturating_sub(2).max(1);
        let last = lines.len().saturating_sub(page);
        top = top.min(last);
        if needs_draw {
            draw_view(stage, view, &lines, top, &word);
        }
        needs_draw = true;
        let key = match poll_input(Duration::from_millis(500)) {
            Some(Input::Key(key)) => key,
            Some(Input::Wheel(step)) => {
                top = top.saturating_add_signed(3 * isize::from(step));
                continue;
            }
            Some(_) => continue,
            None => {
                needs_draw = false;
                continue;
            }
        };
        let has_control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return ViewEnd::Closed,
            KeyCode::Char('c' | 'q') if has_control => return ViewEnd::Closed,
            KeyCode::Up => top = top.saturating_sub(1),
            KeyCode::Down => top += 1,
            KeyCode::PageUp => top = top.saturating_sub(page),
            KeyCode::PageDown | KeyCode::Char(' ') => top += page,
            KeyCode::Home => top = 0,
            KeyCode::End => top = last,
            KeyCode::Char('n') => {
                let next = find_next_line(&lines, top, 1, |line| line.kind == LineKind::You);
                top = next.unwrap_or(top);
            }
            KeyCode::Char('p') => {
                let previous = find_next_line(&lines, top, -1, |line| line.kind == LineKind::You);
                top = previous.unwrap_or(0);
            }
            KeyCode::Char('/') => {
                let typed = ask_text(
                    stage,
                    "Find",
                    &["What are you looking for?".to_string()],
                    "",
                );
                word = fold_case(&typed.unwrap_or_default());
                top = find_next_line(&lines, top, 1, |line| has_word(line, &word))
                    .or_else(|| lines.iter().position(|line| has_word(line, &word)))
                    .unwrap_or(top);
                stage.session.clear();
            }
            KeyCode::Enter => {
                top = find_next_line(&lines, top, 1, |line| has_word(line, &word)).unwrap_or(top);
            }
            KeyCode::Char(letter) if view.keys.iter().any(|(key, _)| *key == letter) => {
                return ViewEnd::Key(letter, top);
            }
            _ => needs_draw = false,
        }
    }
}
