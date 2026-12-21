use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};

use crate::color::Rgb;

const HISTORY_LINES: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellColor {
    Default,
    Indexed(u8),
    Rgb(Rgb),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenCell {
    pub text: String,
    pub fg: CellColor,
    pub bg: CellColor,
    pub is_bold: bool,
    pub is_dim: bool,
    pub is_italic: bool,
    pub is_underlined: bool,
    pub is_inverse: bool,
    pub is_wide: bool,
    pub is_wide_spacer: bool,
    pub link: Option<String>,
}

#[derive(Clone)]
struct ReplyListener {
    replies: Arc<Mutex<Vec<u8>>>,
}

impl EventListener for ReplyListener {
    fn send_event(&self, event: Event) {
        let Event::PtyWrite(text) = event else {
            return;
        };
        if let Ok(mut replies) = self.replies.lock() {
            replies.extend_from_slice(text.as_bytes());
        }
    }
}

struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

pub struct ChatScreen {
    term: Term<ReplyListener>,
    parser: Processor,
    replies: Arc<Mutex<Vec<u8>>>,
}

impl ChatScreen {
    pub fn new(cols: u16, rows: u16) -> ChatScreen {
        let replies = Arc::new(Mutex::new(Vec::new()));
        let listener = ReplyListener {
            replies: Arc::clone(&replies),
        };
        let config = Config {
            scrolling_history: HISTORY_LINES,
            ..Config::default()
        };
        let term = Term::new(config, &size_of(cols, rows), listener);
        ChatScreen {
            term,
            parser: Processor::new(),
            replies,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.term.resize(size_of(cols, rows));
        self.term.grid_mut().clear_history();
    }

    pub fn size(&self) -> (u16, u16) {
        (self.term.columns() as u16, self.term.screen_lines() as u16)
    }

    pub fn take_replies(&mut self) -> Vec<u8> {
        match self.replies.lock() {
            Ok(mut replies) => std::mem::take(&mut *replies),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_scrolled_out(&mut self) -> Vec<Vec<ScreenCell>> {
        if self.is_alt_screen() {
            return Vec::new();
        }
        let history = self.term.grid().history_size() as i32;
        let lines = (-history..0)
            .map(|line| self.read_line(Line(line)))
            .collect();
        self.term.grid_mut().clear_history();
        lines
    }

    pub fn is_alt_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    pub fn cursor(&self) -> (u16, u16) {
        let point = self.term.grid().cursor.point;
        (point.column.0 as u16, point.line.0 as u16)
    }

    pub fn is_cursor_visible(&self) -> bool {
        self.term.mode().contains(TermMode::SHOW_CURSOR)
    }

    pub fn cell(&self, col: u16, row: u16) -> ScreenCell {
        let point = Point::new(Line(row as i32), Column(col as usize));
        convert_cell(&self.term.grid()[point])
    }

    fn read_line(&self, line: Line) -> Vec<ScreenCell> {
        let grid = self.term.grid();
        (0..grid.columns())
            .map(|col| convert_cell(&grid[Point::new(line, Column(col))]))
            .collect()
    }
}

fn size_of(cols: u16, rows: u16) -> Size {
    Size {
        cols: cols.max(1) as usize,
        rows: rows.max(1) as usize,
    }
}

fn convert_cell(cell: &Cell) -> ScreenCell {
    let mut text = cell.c.to_string();
    if let Some(marks) = cell.zerowidth() {
        text.extend(marks);
    }
    ScreenCell {
        text,
        fg: convert_color(cell.fg),
        bg: convert_color(cell.bg),
        is_bold: cell.flags.contains(Flags::BOLD),
        is_dim: cell.flags.contains(Flags::DIM),
        is_italic: cell.flags.contains(Flags::ITALIC),
        is_underlined: cell.flags.intersects(Flags::ALL_UNDERLINES),
        is_inverse: cell.flags.contains(Flags::INVERSE),
        is_wide: cell.flags.contains(Flags::WIDE_CHAR),
        is_wide_spacer: cell.flags.contains(Flags::WIDE_CHAR_SPACER),
        link: cell.hyperlink().map(|link| link.uri().to_string()),
    }
}

fn convert_color(color: Color) -> CellColor {
    match color {
        Color::Spec(rgb) => CellColor::Rgb(Rgb(rgb.r, rgb.g, rgb.b)),
        Color::Indexed(index) => CellColor::Indexed(index),
        Color::Named(name) => convert_named(name),
    }
}

fn convert_named(name: NamedColor) -> CellColor {
    let value = name as usize;
    if value < 16 {
        return CellColor::Indexed(value as u8);
    }
    if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&value) {
        return CellColor::Indexed((value - NamedColor::DimBlack as usize) as u8);
    }
    CellColor::Default
}
