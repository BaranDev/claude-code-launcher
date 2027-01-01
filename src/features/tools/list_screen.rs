use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::text;

pub struct Stage<'a> {
    pub session: &'a mut Session,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
    pub path: String,
}

impl Stage<'_> {
    pub fn name_screen(&self, title: &str) -> String {
        match self.path.is_empty() {
            true => title.to_string(),
            false => format!("{} › {title}", text::clip(&self.path, 40)),
        }
    }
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
    pub close_label: &'a str,
    pub keys: Vec<(char, &'a str)>,
    pub has_keys_on_bar: bool,
}

impl<'a> ListScreen<'a> {
    pub fn new(title: &'a str, intro: Vec<String>, entries: Vec<ListEntry>) -> ListScreen<'a> {
        ListScreen {
            title,
            intro,
            entries,
            enter_label: "choose",
            close_label: "back",
            keys: Vec::new(),
            has_keys_on_bar: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListEnd {
    Picked(usize),
    Key(char, usize),
    Closed,
}

fn list_screen_actions(screen: &ListScreen) -> Vec<ActionGroup> {
    let mut items = Vec::new();
    if !screen.entries.is_empty() {
        items.push(ActionItem::new("Up/Down", "move"));
        items.push(ActionItem::on_bar("Enter", screen.enter_label));
    }
    items.extend(screen.keys.iter().map(|(letter, label)| ActionItem {
        is_on_bar: screen.has_keys_on_bar,
        ..ActionItem::new(&letter.to_string(), label)
    }));
    items.push(ActionItem::on_bar("Esc", screen.close_label));
    vec![
        ActionGroup::new("This page", items),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn find_label_width(entries: &[ListEntry], width: usize) -> usize {
    let measure = |pick: fn(&ListEntry) -> &str| {
        let shown = entries.iter().filter(|entry| !entry.is_heading);
        shown.map(|entry| text::width(pick(entry))).max()
    };
    let label = measure(|entry| &entry.label).unwrap_or(0);
    let note = measure(|entry| &entry.note).unwrap_or(0);
    label.min(width.saturating_sub(4 + note.min(width / 2)))
}

fn push_entry(
    rows: &mut Rows,
    colors: &Colors,
    entry: &ListEntry,
    is_selected: bool,
    label_width: usize,
) {
    let mut line = rows.start_choice(is_selected);
    line.push_within(&rows.style(colors.text), &entry.label, label_width);
    line.pad_to(label_width + 4);
    line.push(&rows.style(colors.dim), &entry.note);
    rows.push_line(line);
}

pub fn place_list(
    screen: &ListScreen,
    title: &str,
    selected: usize,
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, screen.title);
    }
    let mut rows = Rows::new(painter, colors, size.0);
    for (index, line) in screen.intro.iter().enumerate() {
        let color = match index {
            0 => colors.text,
            _ => colors.dim,
        };
        rows.push_hanging(color, "", line);
    }
    let label_width = find_label_width(&screen.entries, rows.width);
    let starts_with_heading = screen.entries.first().is_some_and(|entry| entry.is_heading);
    if !screen.entries.is_empty() && !starts_with_heading {
        rows.push_blank();
    }
    for (index, entry) in screen.entries.iter().enumerate() {
        if entry.is_heading {
            rows.push_blank();
            rows.push_heading(&entry.label);
            continue;
        }
        push_entry(&mut rows, colors, entry, index == selected, label_width);
    }
    let bar = describe_bar(&list_bar_items(&list_screen_actions(screen)));
    place_box(
        painter,
        colors,
        size,
        title,
        &rows,
        Window::Follow,
        &Footer {
            key_rows: 2,
            ..Footer::with_keys(&bar)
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

fn find_clicked_entry(entries: &[ListEntry], placed: &PlacedBox, click: Input) -> Option<usize> {
    let Input::Click { col, row } = click else {
        return None;
    };
    let choice = placed.find_choice(col, row)?;
    let choices = entries.iter().enumerate();
    let mut choices = choices.filter(|(_, entry)| !entry.is_heading);
    choices.nth(choice).map(|(index, _)| index)
}

fn draw_list(
    stage: &mut Stage,
    screen: &ListScreen,
    selected: usize,
    actions: &ActionsBox,
) -> PlacedBox {
    let size = stage.session.size();
    let title = stage.name_screen(screen.title);
    let placed = place_list(screen, &title, selected, size, stage.colors, stage.painter);
    draw_over_backdrop(stage.session, &placed);
    let groups = list_screen_actions(screen);
    draw_actions_box(
        stage.session,
        actions,
        &groups,
        size,
        stage.colors,
        stage.painter,
    );
    placed
}

pub fn run_list(stage: &mut Stage, screen: &ListScreen, first: usize) -> ListEnd {
    let mut selected = find_first_entry(&screen.entries, first);
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    let groups = list_screen_actions(screen);
    let has_entries = screen.entries.iter().any(|entry| !entry.is_heading);
    let mut placed = PlacedBox::default();
    loop {
        if needs_draw {
            placed = draw_list(stage, screen, selected, &actions);
        }
        needs_draw = true;
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            needs_draw = false;
            continue;
        };
        if let Some(step) = actions.take_input(&received, &groups, stage.session.size().1) {
            needs_draw = step == ActionsStep::Redraw;
            continue;
        }
        let key = match received {
            Input::Key(key) => key,
            Input::Wheel(step) => {
                selected = step_selection(&screen.entries, selected, isize::from(step));
                continue;
            }
            Input::Click { .. } => match find_clicked_entry(&screen.entries, &placed, received) {
                Some(index) => return ListEnd::Picked(index),
                None => continue,
            },
            Input::Resize(..) => continue,
        };
        match key.code {
            KeyCode::Up => selected = step_selection(&screen.entries, selected, -1),
            KeyCode::Down => selected = step_selection(&screen.entries, selected, 1),
            KeyCode::Enter if has_entries => return ListEnd::Picked(selected),
            KeyCode::Enter | KeyCode::Esc => return ListEnd::Closed,
            KeyCode::Char('c' | 'q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return ListEnd::Closed;
            }
            KeyCode::Char(letter) => {
                let letter = letter.to_ascii_lowercase();
                if screen.keys.iter().any(|(key, _)| *key == letter) {
                    return ListEnd::Key(letter, selected);
                }
                needs_draw = false;
            }
            _ => needs_draw = false,
        }
    }
}
