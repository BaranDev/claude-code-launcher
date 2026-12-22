use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::skin::Colors;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Mark, Painter};

pub struct Stage<'a> {
    pub session: &'a mut Session,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListEntry {
    pub label: String,
    pub note: String,
    pub is_heading: bool,
}

impl ListEntry {
    pub fn new(label: impl Into<String>, note: impl Into<String>) -> ListEntry {
        ListEntry {
            label: label.into(),
            note: note.into(),
            is_heading: false,
        }
    }

    pub fn heading(label: impl Into<String>) -> ListEntry {
        ListEntry {
            is_heading: true,
            ..ListEntry::new(label, "")
        }
    }
}

pub struct ListScreen<'a> {
    pub title: &'a str,
    pub intro: Vec<String>,
    pub entries: Vec<ListEntry>,
    pub enter_label: &'a str,
    pub keys: Vec<(char, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListEnd {
    Picked(usize),
    Key(char, usize),
    Closed,
}

fn describe_keys(screen: &ListScreen) -> String {
    let mut parts = Vec::new();
    if !screen.entries.is_empty() {
        parts.push(format!("enter {}", screen.enter_label));
    }
    parts.extend(
        screen
            .keys
            .iter()
            .map(|(letter, label)| format!("{letter} {label}")),
    );
    parts.push("esc back".to_string());
    parts.join("   ")
}

pub fn place_list(
    screen: &ListScreen,
    selected: usize,
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, screen.title);
    }
    let mut rows = Rows::new(painter, colors, size.0);
    for line in &screen.intro {
        rows.push_hanging(colors.text, "", line);
    }
    if !screen.intro.is_empty() && !screen.entries.is_empty() {
        rows.push_blank();
    }
    for (index, entry) in screen.entries.iter().enumerate() {
        if entry.is_heading {
            rows.push_heading(&entry.label);
            continue;
        }
        let is_selected = index == selected;
        if is_selected {
            rows.mark_focus();
        }
        let pointer = match is_selected {
            true => format!("{} ", painter.glyph(Mark::Pointer)),
            false => "  ".to_string(),
        };
        let mut line = rows.start_line();
        let label_color = if is_selected {
            colors.accent
        } else {
            colors.text
        };
        line.push(&rows.style(colors.pointer), &pointer);
        line.push(&rows.style(label_color), &entry.label);
        line.push("", "  ");
        line.push(&rows.style(colors.dim), &entry.note);
        rows.push_line(line);
    }
    place_box(
        painter,
        colors,
        size,
        &format!(" {} ", screen.title),
        &rows,
        Window::Follow,
        &Footer {
            text: &describe_keys(screen),
            color: colors.dim,
        },
    )
}

pub fn step_selection(entries: &[ListEntry], selected: usize, step: isize) -> usize {
    let count = entries.len() as isize;
    (1..=count)
        .map(|distance| (selected as isize + step.signum() * distance).rem_euclid(count) as usize)
        .find(|index| !entries[*index].is_heading)
        .unwrap_or(selected)
}

fn find_first_entry(entries: &[ListEntry], wanted: usize) -> usize {
    match entries.get(wanted) {
        Some(entry) if !entry.is_heading => wanted,
        _ => entries
            .iter()
            .position(|entry| !entry.is_heading)
            .unwrap_or(0),
    }
}

pub fn run_list(stage: &mut Stage, screen: &ListScreen, first: usize) -> ListEnd {
    let mut selected = find_first_entry(&screen.entries, first);
    let mut needs_draw = true;
    loop {
        if needs_draw {
            let size = stage.session.size();
            let placed = place_list(screen, selected, size, stage.colors, stage.painter);
            stage.session.clear();
            stage
                .session
                .draw_block(&placed.rows, placed.left, placed.top);
        }
        needs_draw = true;
        let has_entries = screen.entries.iter().any(|entry| !entry.is_heading);
        match poll_input(Duration::from_millis(500)) {
            None => needs_draw = false,
            Some(Input::Wheel(step)) => {
                selected = step_selection(&screen.entries, selected, isize::from(step));
            }
            Some(Input::Key(key)) => match key.code {
                KeyCode::Up => selected = step_selection(&screen.entries, selected, -1),
                KeyCode::Down => selected = step_selection(&screen.entries, selected, 1),
                KeyCode::Enter if has_entries => return ListEnd::Picked(selected),
                KeyCode::Enter | KeyCode::Esc => return ListEnd::Closed,
                KeyCode::Char('c' | 'q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return ListEnd::Closed;
                }
                KeyCode::Char(letter) if screen.keys.iter().any(|(key, _)| *key == letter) => {
                    return ListEnd::Key(letter, selected);
                }
                _ => needs_draw = false,
            },
            Some(Input::Resize(..) | Input::Click { .. }) => {}
        }
    }
}
