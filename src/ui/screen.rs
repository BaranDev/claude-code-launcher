use crate::color::Rgb;
use crate::term::{BOLD, Painter, RESET};
use crate::text;

use super::line::Line;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub fn inner(&self) -> Rect {
        Rect {
            x: self.x + 1,
            y: self.y + 1,
            w: self.w.saturating_sub(2),
            h: self.h.saturating_sub(2),
        }
    }

    pub fn bottom(&self) -> usize {
        self.y + self.h
    }

    pub fn contains(&self, col: usize, row: usize) -> bool {
        (self.x..self.x + self.w).contains(&col) && (self.y..self.bottom()).contains(&row)
    }
}

pub struct BoxStyle<'a> {
    pub border: Rgb,
    pub label: &'a str,
    pub label_color: Rgb,
}

struct BorderGlyphs {
    top_left: &'static str,
    top_right: &'static str,
    bottom_left: &'static str,
    bottom_right: &'static str,
    horizontal: &'static str,
    vertical: &'static str,
}

fn pick_border_glyphs(painter: &Painter) -> BorderGlyphs {
    if !painter.is_unicode() {
        return BorderGlyphs {
            top_left: "+",
            top_right: "+",
            bottom_left: "+",
            bottom_right: "+",
            horizontal: "-",
            vertical: "|",
        };
    }
    BorderGlyphs {
        top_left: "╭",
        top_right: "╮",
        bottom_left: "╰",
        bottom_right: "╯",
        horizontal: "─",
        vertical: "│",
    }
}

struct Piece {
    x: usize,
    width: usize,
    text: String,
}

fn is_reset_sequence(sequence: &str) -> bool {
    sequence == RESET || sequence == "\x1b[m"
}

fn read_escape_sequence(glyphs: &mut std::str::Chars) -> String {
    let mut sequence = String::from("\x1b");
    for code in glyphs.by_ref() {
        sequence.push(code);
        if code.is_ascii_alphabetic() {
            break;
        }
    }
    sequence
}

fn slice_cells(painted: &str, from: usize, to: usize) -> String {
    let mut kept = String::new();
    let mut style = String::new();
    let mut column = 0;
    let mut filled = from;
    let mut is_style_open = false;
    let mut glyphs = painted.chars();
    while let Some(glyph) = glyphs.next() {
        if glyph == '\x1b' {
            let sequence = read_escape_sequence(&mut glyphs);
            match is_reset_sequence(&sequence) {
                true => style.clear(),
                false => style.push_str(&sequence),
            }
            if is_style_open {
                kept.push_str(&sequence);
            }
            continue;
        }
        let glyph_width = text::char_width(glyph);
        let is_inside = column >= from && column + glyph_width <= to;
        let is_mark_of_kept = glyph_width == 0 && column > from && column <= to;
        if is_inside {
            kept.push_str(&" ".repeat(column - filled));
            filled = column + glyph_width;
        }
        if is_inside || is_mark_of_kept {
            if !is_style_open {
                kept.push_str(&style);
                is_style_open = true;
            }
            kept.push(glyph);
        }
        column += glyph_width;
    }
    if is_style_open && !style.is_empty() {
        kept.push_str(RESET);
    }
    kept.push_str(&" ".repeat(to.saturating_sub(filled)));
    kept
}

fn cut_piece(piece: Piece, hole_start: usize, hole_end: usize) -> Vec<Piece> {
    let piece_end = piece.x + piece.width;
    if piece_end <= hole_start || piece.x >= hole_end {
        return vec![piece];
    }
    let mut remains = Vec::new();
    if piece.x < hole_start {
        remains.push(Piece {
            x: piece.x,
            width: hole_start - piece.x,
            text: slice_cells(&piece.text, 0, hole_start - piece.x),
        });
    }
    if piece_end > hole_end {
        remains.push(Piece {
            x: hole_end,
            width: piece_end - hole_end,
            text: slice_cells(&piece.text, hole_end - piece.x, piece.width),
        });
    }
    remains
}

pub struct Screen {
    w: usize,
    rows: Vec<Vec<Piece>>,
}

fn join_pieces(mut pieces: Vec<Piece>, w: usize) -> String {
    pieces.sort_by_key(|piece| piece.x);
    let mut line = String::new();
    let mut column = 0;
    for piece in pieces {
        if piece.x < column || piece.x + piece.width > w {
            continue;
        }
        line.push_str(&" ".repeat(piece.x - column));
        line.push_str(&piece.text);
        column = piece.x + piece.width;
    }
    line.push_str(&" ".repeat(w - column));
    line
}

impl Screen {
    pub fn new(w: usize, h: usize) -> Screen {
        Screen {
            w,
            rows: (0..h).map(|_| Vec::new()).collect(),
        }
    }

    pub fn put(&mut self, x: usize, y: usize, width: usize, text: String) {
        let Some(row) = self.rows.get_mut(y) else {
            return;
        };
        row.push(Piece { x, width, text });
    }

    pub fn clear_area(&mut self, rect: Rect) {
        for row in self.rows.iter_mut().skip(rect.y).take(rect.h) {
            let pieces = std::mem::take(row);
            *row = pieces
                .into_iter()
                .flat_map(|piece| cut_piece(piece, rect.x, rect.x + rect.w))
                .collect();
        }
    }

    pub fn put_line(&mut self, x: usize, y: usize, line: Line) {
        let width = line.width;
        self.put(x, y, width, line.finish());
    }

    pub fn draw_box(&mut self, painter: &Painter, rect: Rect, style: &BoxStyle) {
        if rect.w < 2 || rect.h < 2 {
            return;
        }
        let glyphs = pick_border_glyphs(painter);
        let border = painter.fg(style.border);
        let inner = rect.w - 2;
        let label = match text::width(style.label) <= inner {
            true => style.label,
            false => "",
        };
        let before = (inner - text::width(label)) / 2;
        let after = inner - text::width(label) - before;
        let mut top = Line::new(painter, rect.w);
        top.push(&border, glyphs.top_left);
        top.push(&border, &glyphs.horizontal.repeat(before));
        top.push(&format!("{}{BOLD}", painter.fg(style.label_color)), label);
        top.push(&border, &glyphs.horizontal.repeat(after));
        top.push(&border, glyphs.top_right);
        self.put_line(rect.x, rect.y, top);
        for row in rect.y + 1..rect.bottom() - 1 {
            for column in [rect.x, rect.x + rect.w - 1] {
                let mut side = Line::new(painter, 1);
                side.push(&border, glyphs.vertical);
                self.put_line(column, row, side);
            }
        }
        let mut bottom = Line::new(painter, rect.w);
        bottom.push(&border, glyphs.bottom_left);
        bottom.push(&border, &glyphs.horizontal.repeat(inner));
        bottom.push(&border, glyphs.bottom_right);
        self.put_line(rect.x, rect.bottom() - 1, bottom);
    }

    pub fn into_lines(self) -> Vec<String> {
        let w = self.w;
        self.rows
            .into_iter()
            .map(|pieces| join_pieces(pieces, w))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::ColorMode;

    fn visible_text(line: &str) -> String {
        let mut text = String::new();
        let mut in_escape = false;
        for glyph in line.chars() {
            match (in_escape, glyph) {
                (true, 'm') => in_escape = false,
                (true, _) => {}
                (false, '\x1b') => in_escape = true,
                (false, _) => text.push(glyph),
            }
        }
        text
    }

    fn boxed(painter: &Painter, w: usize, h: usize, label: &str) -> Vec<String> {
        let mut screen = Screen::new(w, h);
        let style = BoxStyle {
            border: Rgb(1, 2, 3),
            label,
            label_color: Rgb(4, 5, 6),
        };
        screen.draw_box(painter, Rect { x: 0, y: 0, w, h }, &style);
        screen
            .into_lines()
            .iter()
            .map(|line| visible_text(line))
            .collect()
    }

    #[test]
    fn draws_a_rounded_box_with_a_centered_label() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        assert_eq!(
            boxed(&painter, 12, 3, " AB "),
            vec!["╭─── AB ───╮", "│          │", "╰──────────╯"]
        );
    }

    #[test]
    fn ascii_boxes_use_plain_glyphs_and_drop_long_labels() {
        let painter = Painter::new(ColorMode::Palette16, false);
        assert_eq!(boxed(&painter, 5, 2, " TOO LONG "), vec!["+---+", "+---+"]);
    }

    #[test]
    fn fills_gaps_and_skips_overlaps() {
        let mut screen = Screen::new(6, 1);
        screen.put(4, 0, 1, "b".to_string());
        screen.put(1, 0, 2, "aa".to_string());
        screen.put(2, 0, 2, "xx".to_string());
        screen.put(5, 0, 3, "far".to_string());
        assert_eq!(screen.into_lines(), vec![" aa b ".to_string()]);
    }

    #[test]
    fn clear_area_cuts_a_wide_piece_and_keeps_both_sides_styled() {
        let mut screen = Screen::new(10, 2);
        screen.put(0, 0, 10, "\x1b[31mabcdefghij\x1b[0m".to_string());
        screen.put(0, 1, 10, "klmnopqrst".to_string());
        screen.clear_area(Rect {
            x: 3,
            y: 0,
            w: 4,
            h: 1,
        });
        screen.put(3, 0, 4, "WXYZ".to_string());
        let lines = screen.into_lines();
        assert_eq!(
            lines[0],
            "\x1b[31mabc\x1b[0mWXYZ\x1b[31mhij\x1b[0m".to_string()
        );
        assert_eq!(lines[1], "klmnopqrst");
    }

    #[test]
    fn clear_area_pads_a_split_wide_glyph_with_blanks() {
        let mut screen = Screen::new(6, 1);
        screen.put(0, 0, 6, "日本語".to_string());
        screen.clear_area(Rect {
            x: 1,
            y: 0,
            w: 2,
            h: 1,
        });
        let line = visible_text(&screen.into_lines()[0]);
        assert_eq!(text::width(&line), 6);
    }

    #[test]
    fn rect_inner_and_contains() {
        let rect = Rect {
            x: 2,
            y: 3,
            w: 4,
            h: 2,
        };
        assert_eq!(rect.inner().h, 0);
        assert!(rect.contains(5, 4));
        assert!(!rect.contains(6, 4));
    }
}
