use std::path::Path;

use crate::color::Rgb;
use crate::features::whats_new::flow::key_cap_text;
use crate::skin::{Colors, SkinIssue};
use crate::term::clicks::{forget_rows, remember_key};
use crate::term::session::Session;
use crate::term::{BOLD, Mark, Painter, RESET};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

const ROOMY_ROWS: usize = 20;

pub struct StatusContext<'a> {
    pub launcher_dir: &'a Path,
    pub active_skin: &'a str,
    pub skin_issues: &'a [SkinIssue],
}

#[derive(Default)]
pub struct PlacedBox {
    pub rows: Vec<String>,
    pub left: usize,
    pub top: usize,
    pub start: usize,
    pub width: usize,
    pub choice_rows: Vec<Option<usize>>,
}

impl PlacedBox {
    pub fn find_choice(&self, col: u16, row: u16) -> Option<usize> {
        let (col, row) = (usize::from(col), Some(usize::from(row)));
        let choice = self.choice_rows.iter().position(|shown| *shown == row);
        choice.filter(|_| (self.left..self.left + self.width).contains(&col))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Follow,
    Offset(usize),
}

#[derive(Clone, Copy)]
pub struct Footer<'a> {
    pub note: Option<(&'a str, Rgb)>,
    pub keys: &'a str,
    pub key_rows: usize,
}

impl<'a> Footer<'a> {
    pub fn with_keys(keys: &'a str) -> Footer<'a> {
        Footer {
            note: None,
            keys,
            key_rows: 1,
        }
    }
}

pub struct Rows<'a> {
    painter: &'a Painter,
    colors: &'a Colors,
    pub width: usize,
    lines: Vec<String>,
    focus_line: usize,
    choices: Vec<usize>,
}

impl Rows<'_> {
    pub fn glyph(&self, mark: Mark) -> String {
        self.painter.glyph(mark)
    }
}

fn box_width(columns: usize) -> usize {
    columns.min(80)
}

pub fn find_padding(columns: usize) -> usize {
    match columns >= 60 {
        true => 4,
        false => 2,
    }
}

fn inner_width(columns: usize) -> usize {
    box_width(columns).saturating_sub(2 * find_padding(columns))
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
        ..PlacedBox::default()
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

fn count_chrome_rows(is_roomy: bool, note_rows: usize, has_keys: bool) -> (usize, usize) {
    match (is_roomy, has_keys) {
        (true, true) => (3, note_rows + 4),
        (true, false) => (3, note_rows + 2),
        (false, _) => (1, note_rows + 2),
    }
}

pub fn count_window_rows(screen_rows: usize) -> usize {
    let (above, below) = count_chrome_rows(screen_rows >= ROOMY_ROWS, 0, true);
    screen_rows.saturating_sub(above + below)
}

fn name_key(painter: &Painter, key: &str) -> String {
    if painter.is_unicode() && key.eq_ignore_ascii_case("up/down") {
        return format!("{}{}", painter.glyph(Mark::Up), painter.glyph(Mark::Down));
    }
    let mut is_start = true;
    key.chars()
        .map(|letter| {
            let shown = match is_start {
                true => letter.to_ascii_uppercase(),
                false => letter,
            };
            is_start = matches!(letter, '+' | '/');
            shown
        })
        .collect()
}

pub fn build_key_cap(painter: &Painter, key: &str) -> String {
    key_cap_text(painter, &name_key(painter, key))
}

pub fn style_key_cap(painter: &Painter, colors: &Colors) -> String {
    match painter.is_unicode() {
        true => format!(
            "{}{}",
            painter.bg(colors.highlight_bg),
            painter.fg(colors.text)
        ),
        false => painter.fg(colors.text),
    }
}

pub fn push_keys(line: &mut Line, painter: &Painter, colors: &Colors, keys: &str) {
    let mut gap = "";
    for part in keys.split("   ").filter(|part| !part.is_empty()) {
        let (key, label) = part.split_once(' ').unwrap_or((part, ""));
        let cap = build_key_cap(painter, key);
        let label = format!(" {label}");
        if text::width(gap) + text::width(&cap) + text::width(&label) > line.count_free_cells() {
            continue;
        }
        remember_key(&format!("{cap}{label}"), key);
        line.push("", gap);
        line.push(&style_key_cap(painter, colors), &cap);
        line.push(&painter.fg(colors.dim), &label);
        gap = "   ";
    }
}

pub fn measure_keys(painter: &Painter, keys: &str) -> usize {
    let cells = |part: &str| {
        let (key, label) = part.split_once(' ').unwrap_or((part, ""));
        text::width(&build_key_cap(painter, key)) + 1 + text::width(label) + 3
    };
    let parts = keys.split("   ").filter(|part| !part.is_empty());
    parts.map(cells).sum::<usize>().saturating_sub(3)
}

fn wrap_keys(painter: &Painter, keys: &str, width: usize, max_rows: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for part in keys.split("   ").filter(|part| !part.is_empty()) {
        let has_row_left = rows.len() < max_rows;
        let last = rows.last_mut().expect("there is always a row");
        let joined = format!("{last}   {part}");
        match has_row_left && measure_keys(painter, &joined) > width {
            true => rows.push(part.to_string()),
            false => *last = joined,
        }
    }
    rows
}

pub fn build_title(painter: &Painter, colors: &Colors, width: usize, title: &str) -> String {
    let mut line = Line::new(painter, width);
    let accent = format!("{}{BOLD}", painter.fg(colors.accent));
    match title.rsplit_once(" › ") {
        Some((path, name)) => {
            line.push(&painter.fg(colors.dim), &format!("{path} › "));
            line.push(&accent, name);
        }
        None => line.push(&accent, title),
    }
    line.finish()
}

pub fn build_rule(painter: &Painter, colors: &Colors, width: usize, hidden_rows: usize) -> String {
    let rule = match painter.is_unicode() {
        true => "─",
        false => "-",
    };
    let hint = match hidden_rows {
        0 => String::new(),
        count => format!(" {count} more below "),
    };
    let mut line = Line::new(painter, width);
    let fill = width.saturating_sub(text::width(&hint) + 2);
    line.push(&painter.fg(colors.border_footer), &rule.repeat(fill));
    line.push(&painter.fg(colors.dim), &hint);
    line.push(&painter.fg(colors.border_footer), &rule.repeat(2));
    line.finish()
}

struct CardFoot {
    notes: Vec<String>,
    note_color: Rgb,
    key_rows: Vec<String>,
    is_roomy: bool,
}

impl CardFoot {
    fn draw(
        &self,
        screen: &mut Screen,
        (painter, colors): (&Painter, &Colors),
        (box_w, box_h, pad): (usize, usize, usize),
        hidden_rows: usize,
    ) {
        if self.key_rows.is_empty() {
            return;
        }
        let width = box_w - 2 * pad;
        let first_keys = box_h - 1 - self.key_rows.len();
        for (offset, keys) in self.key_rows.iter().enumerate() {
            let mut line = Line::new(painter, width);
            push_keys(&mut line, painter, colors, keys);
            screen.put_line(pad, first_keys + offset, line);
        }
        let first_note = first_keys - self.notes.len();
        for (offset, note) in self.notes.iter().enumerate() {
            let mut line = Line::new(painter, width);
            line.push(&painter.fg(self.note_color), note);
            screen.put_line(pad, first_note + offset, line);
        }
        if self.is_roomy {
            let rule = build_rule(painter, colors, box_w - 4, hidden_rows);
            screen.put(2, first_note - 1, box_w - 4, rule);
        }
    }
}

pub fn place_box(
    painter: &Painter,
    colors: &Colors,
    size: (usize, usize),
    title: &str,
    rows: &Rows,
    window: Window,
    footer: &Footer,
) -> PlacedBox {
    let (box_w, pad) = (box_width(size.0), find_padding(size.0));
    let width = box_w - 2 * pad;
    let is_roomy = size.1 >= ROOMY_ROWS;
    let (note, note_color) = footer.note.unwrap_or(("", colors.dim));
    let foot = CardFoot {
        notes: match footer.note {
            Some(_) => text::wrap(note, width, (size.1 / 6).clamp(1, 4)),
            None => Vec::new(),
        },
        note_color,
        key_rows: match (footer.keys.is_empty(), is_roomy) {
            (true, _) => Vec::new(),
            (false, true) => wrap_keys(painter, footer.keys, width, footer.key_rows),
            (false, false) => vec![footer.keys.to_string()],
        },
        is_roomy,
    };
    let (above, below) = count_chrome_rows(
        is_roomy,
        foot.notes.len() + foot.key_rows.len().saturating_sub(1),
        !foot.key_rows.is_empty(),
    );
    let box_h = size.1.min(rows.lines.len() + above + below);
    let window_height = box_h - above - below;
    let start = find_window_start(rows, window, window_height);
    let mut screen = Screen::new(box_w, box_h);
    let rect = Rect {
        x: 0,
        y: 0,
        w: box_w,
        h: box_h,
    };
    let border_label = match is_roomy {
        true => String::new(),
        false => format!(" {title} "),
    };
    let style = BoxStyle {
        border: colors.border_details,
        label: &border_label,
        label_color: colors.accent,
    };
    screen.draw_box(painter, rect, &style);
    if is_roomy {
        screen.put(pad, 2, width, build_title(painter, colors, width, title));
    }
    let shown = rows.lines.iter().skip(start).take(window_height);
    for (offset, row) in shown.enumerate() {
        screen.put(pad, above + offset, width, row.clone());
    }
    let hidden_rows = rows.lines.len() - start - window_height.min(rows.lines.len() - start);
    foot.draw(
        &mut screen,
        (painter, colors),
        (box_w, box_h, pad),
        hidden_rows,
    );
    let top = (size.1 - box_h) / 2;
    let find_shown_row = |line: &usize| {
        let offset = line.checked_sub(start)?;
        (offset < window_height).then_some(top + above + offset)
    };
    PlacedBox {
        rows: screen.into_lines(),
        left: (size.0 - box_w) / 2,
        top,
        start,
        width: box_w,
        choice_rows: rows.choices.iter().map(find_shown_row).collect(),
    }
}

fn dim_rows(rows: &[String]) -> Vec<String> {
    let resume = format!("{RESET}\x1b[2m");
    rows.iter()
        .map(|row| format!("\x1b[2m{}{RESET}", row.replace(RESET, &resume)))
        .collect()
}

pub fn draw_over_backdrop(session: &mut Session, placed: &PlacedBox) {
    match session.backdrop.len() == session.size().1 {
        true => session.queue_rows(&dim_rows(&session.backdrop), 0),
        false => session.clear(),
    }
    forget_rows();
    session.draw_block(&placed.rows, placed.left, placed.top);
}

impl<'a> Rows<'a> {
    pub fn new(painter: &'a Painter, colors: &'a Colors, columns: usize) -> Rows<'a> {
        Rows {
            painter,
            colors,
            width: inner_width(columns),
            lines: Vec::new(),
            focus_line: 0,
            choices: Vec::new(),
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

    pub fn push_about(&mut self, about: &str) {
        self.push_hanging(self.colors.dim, "", about);
        self.push_blank();
    }

    pub fn start_choice(&mut self, is_selected: bool) -> Line<'a> {
        self.choices.push(self.lines.len());
        let mut line = self.start_line();
        if is_selected {
            self.mark_focus();
            line = line.on_background(self.colors.highlight_bg);
        }
        let pointer = match is_selected {
            true => self.glyph(Mark::Pointer),
            false => " ".to_string(),
        };
        line.push(&self.style(self.colors.pointer), &format!("{pointer} "));
        line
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
