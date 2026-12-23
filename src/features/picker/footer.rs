use std::time::Duration;

use crate::skin::Colors;
use crate::term::{Mark, Painter};
use crate::ui::Line;

use super::Picker;
use super::actions_list::bar_items;

type Cell = (String, char);

pub(super) fn build_footer_line<'a>(
    picker: &Picker,
    has_chats: bool,
    colors: &Colors,
    painter: &'a Painter,
    width: usize,
) -> Line<'a> {
    let mut cells = list_credit_cells(colors, painter);
    let hints = list_hint_cells(picker, has_chats, colors, painter);
    let step = count_slide_steps(picker.opened_at.elapsed());
    cells.extend(slide_cells(hints, width.saturating_sub(cells.len()), step));
    let mut line = Line::new(painter, width);
    for (style, text) in group_cells(cells) {
        line.push(&style, &text);
    }
    line
}

pub(super) fn is_footer_sliding(
    picker: &Picker,
    has_chats: bool,
    colors: &Colors,
    painter: &Painter,
    width: usize,
) -> bool {
    let hints = list_hint_cells(picker, has_chats, colors, painter);
    list_credit_cells(colors, painter).len() + hints.len() > width
}

fn split_into_cells(pieces: Vec<(String, String)>) -> Vec<Cell> {
    pieces
        .into_iter()
        .flat_map(|(style, text)| {
            text.chars()
                .map(|letter| (style.clone(), letter))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn list_credit_cells(colors: &Colors, painter: &Painter) -> Vec<Cell> {
    let logo = match painter.is_unicode() {
        true => "\u{2897}\u{28f6}\u{287a}",
        false => "",
    };
    split_into_cells(vec![
        (String::new(), " ".to_string()),
        (painter.fg(colors.accent), format!("{logo}barandev")),
        (String::new(), "   ".to_string()),
    ])
}

fn list_hint_cells(
    picker: &Picker,
    has_chats: bool,
    colors: &Colors,
    painter: &Painter,
) -> Vec<Cell> {
    let key_style = painter.fg(colors.accent);
    let dim_style = painter.fg(colors.dim);
    let mut pieces = Vec::new();
    for (index, item) in bar_items(picker, has_chats).into_iter().enumerate() {
        let key = item
            .key
            .replace('↑', &painter.glyph(Mark::Up))
            .replace('↓', &painter.glyph(Mark::Down));
        if index > 0 {
            pieces.push((String::new(), "   ".to_string()));
        }
        pieces.push((key_style.clone(), key));
        pieces.push((String::new(), " ".to_string()));
        pieces.push((dim_style.clone(), item.label));
    }
    split_into_cells(pieces)
}

pub(super) fn count_slide_steps(elapsed: Duration) -> usize {
    (elapsed.as_millis().saturating_sub(1500) / 150) as usize
}

pub(super) fn slide_items<T: Clone>(items: &[T], blank: T, step: usize) -> impl Iterator<Item = T> {
    let mut looped = items.to_vec();
    looped.extend(std::iter::repeat_n(blank, 6));
    let start = step % looped.len();
    looped.into_iter().cycle().skip(start)
}

pub(super) fn slide_cells(cells: Vec<Cell>, width: usize, step: usize) -> Vec<Cell> {
    if cells.len() <= width {
        return cells;
    }
    slide_items(&cells, (String::new(), ' '), step)
        .take(width)
        .collect()
}

fn group_cells(cells: Vec<Cell>) -> Vec<(String, String)> {
    let mut groups: Vec<(String, String)> = Vec::new();
    for (style, letter) in cells {
        match groups.last_mut() {
            Some((last_style, text)) if *last_style == style => text.push(letter),
            _ => groups.push((style, letter.to_string())),
        }
    }
    groups
}
