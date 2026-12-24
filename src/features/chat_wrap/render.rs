use super::look::ChatLook;
use super::screen::{CellColor, CellText, ChatScreen, ScreenCell, extended_color};
use crate::color::{Rgb, is_gray, mix};

#[derive(Clone, Debug, PartialEq)]
pub struct PaintedCell {
    pub text: CellText,
    pub fg: Rgb,
    pub bg: Rgb,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_underlined: bool,
    pub is_wide_spacer: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub cols: u16,
    pub rows: u16,
    pub cells: Vec<PaintedCell>,
}

pub fn resolve_color(color: CellColor, look: &ChatLook, fallback: Rgb) -> Rgb {
    match color {
        CellColor::Default => fallback,
        CellColor::Rgb(rgb) => rgb,
        CellColor::Indexed(index) if index < 16 => look.palette[usize::from(index)],
        CellColor::Indexed(index) => extended_color(usize::from(index)),
    }
}

pub fn paint_frame(screen: &ChatScreen, look: &ChatLook, backdrop: &[Rgb]) -> Frame {
    let (cols, rows) = screen.size();
    let cells = (0..rows)
        .flat_map(|row| (0..cols).map(move |col| (col, row)))
        .map(|(col, row)| {
            let backdrop_color = backdrop
                .get(usize::from(row) * usize::from(cols) + usize::from(col))
                .copied()
                .unwrap_or(look.base);
            paint_cell(screen.cell(col, row), look, backdrop_color)
        })
        .collect();
    Frame { cols, rows, cells }
}

fn paint_cell(cell: ScreenCell, look: &ChatLook, backdrop_color: Rgb) -> PaintedCell {
    let (fg, bg) = resolve_cell_colors(&cell, look, backdrop_color);
    let text = match cell.is_hidden {
        true => CellText::One(' '),
        false => cell.text,
    };
    PaintedCell {
        text,
        fg,
        bg,
        is_bold: cell.is_bold,
        is_italic: cell.is_italic,
        is_underlined: cell.is_underlined,
        is_wide_spacer: cell.is_wide_spacer,
        link: cell.link,
    }
}

fn is_message_background(color: CellColor) -> bool {
    let CellColor::Rgb(rgb) = color else {
        return false;
    };
    is_gray(rgb) && (20..=252).contains(&rgb.0)
}

fn resolve_text_on_message(color: CellColor, look: &ChatLook) -> Rgb {
    match color {
        CellColor::Rgb(rgb) if is_gray(rgb) => look.foreground,
        _ => resolve_color(color, look, look.foreground),
    }
}

fn resolve_cell_colors(cell: &ScreenCell, look: &ChatLook, default_bg: Rgb) -> (Rgb, Rgb) {
    let message_background = look
        .message_background
        .filter(|_| !cell.is_inverse && is_message_background(cell.bg));
    if let Some(bg) = message_background {
        return (resolve_text_on_message(cell.fg, look), bg);
    }
    let mut fg = resolve_color(cell.fg, look, look.foreground);
    let mut bg = resolve_color(cell.bg, look, default_bg);
    if cell.is_inverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    if cell.is_dim {
        fg = mix(fg, bg, 0.5);
    }
    (fg, bg)
}

pub fn write_frame_diff(
    previous: Option<&Frame>,
    next: &Frame,
    cursor: Option<(u16, u16)>,
) -> Vec<u8> {
    let previous = previous.filter(|frame| frame.cols == next.cols && frame.rows == next.rows);
    let mut writer = DiffWriter::default();
    writer.out.push_str("\x1b[?2026h\x1b[?25l");
    for row in 0..next.rows {
        for col in 0..next.cols {
            let index = usize::from(row) * usize::from(next.cols) + usize::from(col);
            let cell = &next.cells[index];
            let is_unchanged = previous.is_some_and(|frame| frame.cells[index] == *cell);
            if cell.is_wide_spacer || is_unchanged {
                continue;
            }
            let is_wide = is_wide_cell(next, index, col);
            writer.write_cell(cell, (col, row), is_wide);
        }
    }
    writer.finish(cursor)
}

fn is_wide_cell(frame: &Frame, index: usize, col: u16) -> bool {
    col + 1 < frame.cols && frame.cells[index + 1].is_wide_spacer
}

#[derive(Default)]
struct DiffWriter {
    out: String,
    position: Option<(u16, u16)>,
    style: Option<PaintedCell>,
}

impl DiffWriter {
    fn write_cell(&mut self, cell: &PaintedCell, (col, row): (u16, u16), is_wide: bool) {
        if self.position != Some((col, row)) {
            self.out.push_str(&format!("\x1b[{};{}H", row + 1, col + 1));
        }
        if !self
            .style
            .as_ref()
            .is_some_and(|style| has_same_style(style, cell))
        {
            self.out.push_str(&sgr_for(cell));
            self.style = Some(cell.clone());
        }
        self.push_text(cell);
        self.position = match cell.text {
            CellText::Joined(_) => None,
            CellText::One(_) => Some((col + if is_wide { 2 } else { 1 }, row)),
        };
    }

    fn push_text(&mut self, cell: &PaintedCell) {
        let Some(link) = &cell.link else {
            cell.text.push_onto(&mut self.out);
            return;
        };
        self.out.push_str(&format!("\x1b]8;;{link}\x1b\\"));
        cell.text.push_onto(&mut self.out);
        self.out.push_str("\x1b]8;;\x1b\\");
    }

    fn finish(mut self, cursor: Option<(u16, u16)>) -> Vec<u8> {
        if self.style.is_some() {
            self.out.push_str("\x1b[0m");
        }
        if let Some((col, row)) = cursor {
            self.out
                .push_str(&format!("\x1b[{};{}H\x1b[?25h", row + 1, col + 1));
        }
        self.out.push_str("\x1b[?2026l");
        self.out.into_bytes()
    }
}

fn has_same_style(a: &PaintedCell, b: &PaintedCell) -> bool {
    a.fg == b.fg
        && a.bg == b.bg
        && a.is_bold == b.is_bold
        && a.is_italic == b.is_italic
        && a.is_underlined == b.is_underlined
}

fn sgr_for(cell: &PaintedCell) -> String {
    let Rgb(fr, fg, fb) = cell.fg;
    let Rgb(br, bg, bb) = cell.bg;
    format!(
        "\x1b[0{}38;2;{fr};{fg};{fb};48;2;{br};{bg};{bb}m",
        attribute_codes(cell.is_bold, cell.is_italic, cell.is_underlined)
    )
}

fn attribute_codes(is_bold: bool, is_italic: bool, is_underlined: bool) -> String {
    let flags = [(is_bold, ";1"), (is_italic, ";3"), (is_underlined, ";4")];
    let codes: String = flags
        .iter()
        .filter(|(is_set, _)| *is_set)
        .map(|(_, code)| *code)
        .collect();
    format!("{codes};")
}

type PlainStyle = (Rgb, Option<Rgb>, bool, bool, bool);

pub fn write_plain_line(line: &[ScreenCell], look: &ChatLook) -> Vec<u8> {
    let mut out = String::from("\x1b[2K");
    let mut last_style: Option<PlainStyle> = None;
    for cell in line.iter().filter(|cell| !cell.is_wide_spacer) {
        let style = plain_style(cell, look);
        if last_style != Some(style) {
            out.push_str(&plain_sgr(style));
            last_style = Some(style);
        }
        match cell.is_hidden {
            true => out.push(' '),
            false => cell.text.push_onto(&mut out),
        }
    }
    out.push_str("\x1b[0m");
    out.into_bytes()
}

fn plain_style(cell: &ScreenCell, look: &ChatLook) -> PlainStyle {
    let (fg, bg) = resolve_cell_colors(cell, look, look.base);
    let is_terminal_default = cell.bg == CellColor::Default && !cell.is_inverse;
    let bg = match is_terminal_default {
        true => None,
        false => Some(bg),
    };
    (fg, bg, cell.is_bold, cell.is_italic, cell.is_underlined)
}

fn plain_sgr((Rgb(r, g, b), bg, is_bold, is_italic, is_underlined): PlainStyle) -> String {
    let attributes = attribute_codes(is_bold, is_italic, is_underlined);
    match bg {
        None => format!("\x1b[0{attributes}38;2;{r};{g};{b}m\x1b[49m"),
        Some(Rgb(br, bg, bb)) => {
            format!("\x1b[0{attributes}38;2;{r};{g};{b};48;2;{br};{bg};{bb}m")
        }
    }
}
