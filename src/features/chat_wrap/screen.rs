use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb as VteRgb};

use crate::color::{ANSI16, Rgb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellColor {
    Default,
    Indexed(u8),
    Rgb(Rgb),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CellText {
    One(char),
    Joined(String),
}

impl CellText {
    pub fn push_onto(&self, out: &mut String) {
        match self {
            CellText::One(letter) => out.push(*letter),
            CellText::Joined(text) => out.push_str(text),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenCell {
    pub text: CellText,
    pub fg: CellColor,
    pub bg: CellColor,
    pub is_bold: bool,
    pub is_dim: bool,
    pub is_italic: bool,
    pub is_underlined: bool,
    pub is_inverse: bool,
    pub is_wide: bool,
    pub is_wide_spacer: bool,
    pub is_hidden: bool,
    pub link: Option<String>,
}

const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

struct QueryState {
    replies: Vec<u8>,
    foreground: Rgb,
    background: Rgb,
    palette: [Rgb; 16],
    cols: u16,
    rows: u16,
}

#[derive(Clone)]
struct ReplyListener {
    state: Arc<Mutex<QueryState>>,
}

impl EventListener for ReplyListener {
    fn send_event(&self, event: Event) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let reply = match event {
            Event::PtyWrite(text) => text,
            Event::TextAreaSizeRequest(format) => format(state.window_size()),
            Event::ColorRequest(index, format) => format(state.color_at(index)),
            _ => return,
        };
        state.replies.extend_from_slice(reply.as_bytes());
    }
}

impl QueryState {
    fn window_size(&self) -> WindowSize {
        WindowSize {
            num_lines: self.rows,
            num_cols: self.cols,
            cell_width: 8,
            cell_height: 16,
        }
    }

    fn color_at(&self, index: usize) -> VteRgb {
        let Rgb(r, g, b) = self.query_color(index);
        VteRgb { r, g, b }
    }

    fn query_color(&self, index: usize) -> Rgb {
        match index {
            0..=15 => self.palette[index],
            16..=255 => extended_color(index),
            257 => self.background,
            _ => self.foreground,
        }
    }
}

pub(super) fn extended_color(index: usize) -> Rgb {
    match index {
        232..=255 => {
            let level = 8 + 10 * (index - 232) as u8;
            Rgb(level, level, level)
        }
        _ => cube_color(index - 16),
    }
}

fn cube_color(offset: usize) -> Rgb {
    Rgb(
        CUBE_LEVELS[offset / 36],
        CUBE_LEVELS[offset / 6 % 6],
        CUBE_LEVELS[offset % 6],
    )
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
    state: Arc<Mutex<QueryState>>,
    has_resize_history: bool,
}

impl ChatScreen {
    pub fn new(cols: u16, rows: u16) -> ChatScreen {
        let (cols, rows) = (cols.max(1), rows.max(1));
        let state = Arc::new(Mutex::new(QueryState {
            replies: Vec::new(),
            foreground: Rgb(229, 229, 229),
            background: Rgb(0, 0, 0),
            palette: ANSI16,
            cols,
            rows,
        }));
        let listener = ReplyListener {
            state: Arc::clone(&state),
        };
        let config = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        let term = Term::new(config, &size_of(cols, rows), listener);
        ChatScreen {
            term,
            parser: Processor::new(),
            state,
            has_resize_history: false,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.term.resize(size_of(cols, rows));
        if let Ok(mut state) = self.state.lock() {
            state.cols = cols.max(1);
            state.rows = rows.max(1);
        }
        self.term.grid_mut().clear_history();
        self.has_resize_history = self.is_alt_screen();
    }

    pub fn size(&self) -> (u16, u16) {
        (self.term.columns() as u16, self.term.screen_lines() as u16)
    }

    pub fn take_replies(&mut self) -> Vec<u8> {
        match self.state.lock() {
            Ok(mut state) => std::mem::take(&mut state.replies),
            Err(_) => Vec::new(),
        }
    }

    pub fn set_query_colors(&mut self, foreground: Rgb, background: Rgb, palette: [Rgb; 16]) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state.foreground = foreground;
        state.background = background;
        state.palette = palette;
    }

    pub fn take_scrolled_out(&mut self) -> Vec<Vec<ScreenCell>> {
        if self.is_alt_screen() {
            return Vec::new();
        }
        if std::mem::take(&mut self.has_resize_history) {
            self.term.grid_mut().clear_history();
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
    let text = match cell.zerowidth() {
        Some(marks) if !marks.is_empty() => {
            CellText::Joined(std::iter::once(&cell.c).chain(marks).collect())
        }
        _ => CellText::One(cell.c),
    };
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
        is_hidden: cell.flags.contains(Flags::HIDDEN),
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
