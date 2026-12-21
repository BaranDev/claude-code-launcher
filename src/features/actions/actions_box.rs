use crate::features::actions::{ActionGroup, ActionsBox};
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::features::whats_new::flow::{key_cap_text, pad_cells};
use crate::features::whats_new::format::key_style;

use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;
use crate::text;

fn cap_width(groups: &[ActionGroup], painter: &Painter) -> usize {
    groups
        .iter()
        .flat_map(|group| group.items.iter())
        .map(|item| text::width(&key_cap_text(painter, &item.key)))
        .max()
        .unwrap_or(0)
}

fn push_group(
    rows: &mut Rows,
    painter: &Painter,
    colors: &Colors,
    group: &ActionGroup,
    cap: usize,
) {
    rows.push_heading(&group.title);
    for item in &group.items {
        let mut line = rows.start_line();
        line.push(
            &key_style(painter, colors),
            &pad_cells(&key_cap_text(painter, &item.key), cap),
        );
        line.push(&painter.fg(colors.text), &format!(" {}", item.label));
        rows.push_line(line);
    }
}

fn build_rows<'a>(
    groups: &[ActionGroup],
    painter: &'a Painter,
    colors: &'a Colors,
    columns: usize,
) -> Rows<'a> {
    let mut rows = Rows::new(painter, colors, columns);
    let cap = cap_width(groups, painter);
    for (index, group) in groups.iter().enumerate() {
        if index > 0 {
            rows.push_blank();
        }
        push_group(&mut rows, painter, colors, group, cap);
    }
    rows
}

pub fn place_actions_box(
    groups: &[ActionGroup],
    scroll: usize,
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "actions box");
    }
    let rows = build_rows(groups, painter, colors, size.0);
    let footer = Footer {
        text: "Up/Down scroll   Esc or ctrl+k close",
        color: colors.dim,
    };
    place_box(
        painter,
        colors,
        size,
        " Actions ",
        &rows,
        Window::Offset(scroll),
        &footer,
    )
}

pub fn draw_actions_box(
    session: &mut Session,
    actions: &ActionsBox,
    groups: &[ActionGroup],
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) {
    if !actions.is_open() {
        return;
    }
    let placed = place_actions_box(groups, actions.scroll(), size, colors, painter);
    session.draw_block(&placed.rows, placed.left, placed.top);
}
