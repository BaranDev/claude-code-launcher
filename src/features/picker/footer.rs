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
    let cells = list_footer_cells(picker, has_chats, colors, painter);
    let step = count_slide_steps(picker.opened_at.elapsed());
    let mut line = Line::new(painter, width);
    for (style, text) in group_cells(slide_cells(cells, width, step)) {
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
    list_footer_cells(picker, has_chats, colors, painter).len() > width
}

fn list_footer_cells(
    picker: &Picker,
    has_chats: bool,
    colors: &Colors,
    painter: &Painter,
) -> Vec<Cell> {
    let key_style = painter.fg(colors.accent);
    let dim_style = painter.fg(colors.dim);
    let logo = match painter.is_unicode() {
        true => "\u{2897}\u{28f6}\u{287a}",
        false => "",
    };
    let mut pieces = vec![
        (String::new(), " ".to_string()),
        (key_style.clone(), format!("{logo}barandev")),
    ];
    for item in bar_items(picker, has_chats) {
        let key = item
            .key
            .replace('↑', &painter.glyph(Mark::Up))
            .replace('↓', &painter.glyph(Mark::Down));
        pieces.push((String::new(), "   ".to_string()));
        pieces.push((key_style.clone(), key));
        pieces.push((String::new(), " ".to_string()));
        pieces.push((dim_style.clone(), item.label));
    }
    pieces
        .into_iter()
        .flat_map(|(style, text)| {
            text.chars()
                .map(|letter| (style.clone(), letter))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn count_slide_steps(elapsed: Duration) -> usize {
    (elapsed.as_millis().saturating_sub(1500) / 150) as usize
}

pub(super) fn slide_cells(mut cells: Vec<Cell>, width: usize, step: usize) -> Vec<Cell> {
    if cells.len() <= width {
        return cells;
    }
    cells.extend(std::iter::repeat_n((String::new(), ' '), 6));
    let start = step % cells.len();
    cells
        .iter()
        .cycle()
        .skip(start)
        .take(width)
        .cloned()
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
