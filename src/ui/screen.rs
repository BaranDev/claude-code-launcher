use crate::color::Rgb;
use crate::term::{BOLD, Painter};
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
