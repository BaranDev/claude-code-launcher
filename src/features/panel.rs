use std::path::Path;

use crate::color::Rgb;
use crate::skin::{Colors, SkinIssue};
use crate::term::session::Session;
use crate::term::{BOLD, Mark, Painter, RESET};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

pub struct StatusContext<'a> {
    pub launcher_dir: &'a Path,
    pub active_skin: &'a str,
    pub skin_issues: &'a [SkinIssue],
}

pub struct PlacedBox {
    pub rows: Vec<String>,
    pub left: usize,
    pub top: usize,
    pub start: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Follow,
    Offset(usize),
}

pub struct Footer<'a> {
    pub text: &'a str,
    pub color: Rgb,
}

pub struct Rows<'a> {
    painter: &'a Painter,
    colors: &'a Colors,
    pub width: usize,
    lines: Vec<String>,
    focus_line: usize,
}

impl Rows<'_> {
    pub fn glyph(&self, mark: Mark) -> String {
        self.painter.glyph(mark)
    }
}

pub fn box_width(columns: usize) -> usize {
    columns.min(72)
}

pub fn is_too_small(size: (usize, usize)) -> bool {
    size.0 < 40 || size.1 < 8
}

fn build_too_small_line(
    painter: &Painter,
    colors: &Colors,
    columns: usize,
    subject: &str,
) -> String {
    let mut line = Line::new(painter, columns);
    line.push(
        &painter.fg(colors.dim),
        &format!("terminal too small for the {subject}"),
    );
    line.finish()
}

pub fn place_too_small_message(
    painter: &Painter,
    colors: &Colors,
    columns: usize,
    subject: &str,
) -> PlacedBox {
    PlacedBox {
        rows: vec![build_too_small_line(painter, colors, columns, subject)],
        left: 0,
        top: 0,
        start: 0,
    }
}

fn find_window_start(rows: &Rows, window: Window, window_height: usize) -> usize {
    let furthest = rows.lines.len().saturating_sub(window_height);
    match window {
        Window::Offset(offset) => offset.min(furthest),
        Window::Follow => (rows.focus_line + 1)
            .saturating_sub(window_height)
            .min(furthest),
    }
}

pub fn place_box(
    painter: &Painter,
    colors: &Colors,
    size: (usize, usize),
    label: &str,
    rows: &Rows,
    window: Window,
    footer: &Footer,
) -> PlacedBox {
    let box_w = box_width(size.0);
    let box_h = size.1.min(rows.lines.len() + 3);
    let window_height = box_h - 3;
    let start = find_window_start(rows, window, window_height);
    let mut screen = Screen::new(box_w, box_h);
    let rect = Rect {
        x: 0,
        y: 0,
        w: box_w,
        h: box_h,
    };
    let style = BoxStyle {
        border: colors.border_details,
        label,
        label_color: colors.label,
    };
    screen.draw_box(painter, rect, &style);
    for (offset, row) in rows
        .lines
        .iter()
        .skip(start)
        .take(window_height)
        .enumerate()
    {
        screen.put(2, 1 + offset, box_w - 4, row.clone());
    }
    let mut footer_line = Line::new(painter, box_w - 4);
    footer_line.push(&painter.fg(footer.color), footer.text);
    screen.put_line(2, box_h - 2, footer_line);
    PlacedBox {
        rows: screen.into_lines(),
        left: (size.0 - box_w) / 2,
        top: (size.1 - box_h) / 2,
        start,
    }
}

fn dim_rows(rows: &[String]) -> Vec<String> {
    let resume = format!("{RESET}\x1b[2m");
    rows.iter()
        .map(|row| format!("\x1b[2m{}{RESET}", row.replace(RESET, &resume)))
        .collect()
}

pub fn draw_over_backdrop(session: &mut Session, backdrop: &[String], placed: &PlacedBox) {
    session.queue_rows(&dim_rows(backdrop), 0);
    session.draw_block(&placed.rows, placed.left, placed.top);
}

impl<'a> Rows<'a> {
    pub fn new(painter: &'a Painter, colors: &'a Colors, columns: usize) -> Rows<'a> {
        Rows {
            painter,
            colors,
            width: box_width(columns).saturating_sub(4),
            lines: Vec::new(),
            focus_line: 0,
        }
    }

    pub fn into_lines(self) -> Vec<String> {
        self.lines
    }

    pub fn mark_focus(&mut self) {
        self.focus_line = self.lines.len();
    }

    pub fn start_line(&self) -> Line<'a> {
        Line::new(self.painter, self.width)
    }

    pub fn style(&self, color: Rgb) -> String {
        self.painter.fg(color)
    }

    pub fn push_line(&mut self, line: Line) {
        self.lines.push(line.finish());
    }

    pub fn push_blank(&mut self) {
        let line = self.start_line();
        self.push_line(line);
    }

    pub fn push_heading(&mut self, title: &str) {
        let mut line = self.start_line();
        let style = format!("{}{BOLD}", self.style(self.colors.label));
        line.push(&style, title);
        self.push_line(line);
    }

    pub fn push_text(&mut self, color: Rgb, text: &str) {
        let mut line = self.start_line();
        line.push(&self.style(color), text);
        self.push_line(line);
    }

    pub fn push_wrapped(&mut self, color: Rgb, indent: &str, reason: &str) {
        let room = self.width.saturating_sub(text::width(indent));
        for part in text::wrap(reason, room, 2) {
            self.push_text(color, &format!("{indent}{part}"));
        }
    }

    pub fn push_hanging(&mut self, color: Rgb, marker: &str, item: &str) {
        let indent = " ".repeat(text::width(marker));
        let room = self.width.saturating_sub(text::width(marker));
        for (index, part) in text::wrap(item, room, usize::MAX).iter().enumerate() {
            let lead = match index == 0 {
                true => marker,
                false => &indent,
            };
            self.push_text(color, &format!("{lead}{part}"));
        }
    }
}
