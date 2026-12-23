use std::borrow::Cow;
use std::collections::HashMap;

use crate::color::{self, Rgb, mix, ramp};
use crate::term::{Painter, RESET};
use crate::text;

const BLACK: Rgb = Rgb(0, 0, 0);

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<Rgb>,
    overlay: HashMap<(usize, usize), (String, Rgb)>,
}

impl Canvas {
    pub fn new(w: usize, h: usize, fill: Rgb) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![fill; w * h],
            overlay: HashMap::new(),
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Rgb {
        if x >= self.w || y >= self.h {
            return BLACK;
        }
        self.px[y * self.w + x]
    }

    pub fn set(&mut self, x: usize, y: usize, c: Rgb) {
        if x >= self.w || y >= self.h {
            return;
        }
        self.px[y * self.w + x] = c;
    }

    pub fn blend(&mut self, x: usize, y: usize, c: Rgb, alpha: f32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let blended = mix(self.get(x, y), c, alpha);
        self.set(x, y, blended);
    }

    pub fn melt_edges(&mut self, edge: Rgb) {
        color::melt_edges(&mut self.px, edge, self.w, 1, 5);
    }

    pub fn put_text(&mut self, row: usize, col: usize, text: &str, stops: &[Rgb]) {
        let last = text::width(text).saturating_sub(1).max(1) as f32;
        let mut offset = 0;
        let mut previous_key = None;
        for glyph in text.chars() {
            let glyph_width = text::char_width(glyph);
            if glyph_width == 0 {
                self.append_mark(previous_key, glyph);
                continue;
            }
            let column = col + offset;
            if column + glyph_width > self.w {
                break;
            }
            let color = ramp(stops, offset as f32 / last);
            self.overlay
                .insert((row, column), (glyph.to_string(), color));
            if glyph_width == 2 {
                self.overlay
                    .insert((row, column + 1), (String::new(), color));
            }
            previous_key = Some((row, column));
            offset += glyph_width;
        }
    }

    pub fn overlay_at(&self, row: usize, col: usize) -> Option<(&str, Rgb)> {
        let (glyph, color) = self.overlay.get(&(row, col))?;
        Some((glyph.as_str(), *color))
    }

    fn append_mark(&mut self, key: Option<(usize, usize)>, mark: char) {
        let Some(key) = key else {
            return;
        };
        if let Some((glyph, _)) = self.overlay.get_mut(&key) {
            glyph.push(mark);
        }
    }

    fn cell_at(&self, painter: &Painter, row: usize, x: usize) -> (Cow<'_, str>, Rgb, Rgb) {
        let top = self.get(x, 2 * row);
        let bottom = self.get(x, 2 * row + 1);
        if let Some((glyph, color)) = self.overlay.get(&(row, x)) {
            let backdrop = mix(mix(top, bottom, 0.5), BLACK, 0.5);
            return (Cow::Borrowed(glyph.as_str()), *color, backdrop);
        }
        if !painter.is_unicode() {
            return (Cow::Borrowed(" "), top, mix(top, bottom, 0.5));
        }
        if top == bottom {
            return (Cow::Borrowed(" "), top, bottom);
        }
        (Cow::Borrowed("▀"), top, bottom)
    }

    pub fn to_lines(&self, painter: &Painter) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.h / 2);
        for row in 0..self.h / 2 {
            let mut line = String::with_capacity(self.w * 24);
            let mut current_fg = None;
            let mut current_bg = None;
            for x in 0..self.w {
                let (glyph, fg, bg) = self.cell_at(painter, row, x);
                if current_bg != Some(bg) {
                    line.push_str(&painter.bg(bg));
                    current_bg = Some(bg);
                }
                if glyph != " " && !glyph.is_empty() && current_fg != Some(fg) {
                    line.push_str(&painter.fg(fg));
                    current_fg = Some(fg);
                }
                line.push_str(&glyph);
            }
            line.push_str(RESET);
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::ColorMode;

    fn truecolor() -> Painter {
        Painter::new(ColorMode::TrueColor, true)
    }

    #[test]
    fn half_block_uses_top_as_fg_bottom_as_bg() {
        let mut c = Canvas::new(1, 2, Rgb(0, 0, 0));
        c.set(0, 0, Rgb(255, 0, 0));
        c.set(0, 1, Rgb(0, 0, 255));
        assert_eq!(
            c.to_lines(&truecolor())[0],
            "\x1b[48;2;0;0;255m\x1b[38;2;255;0;0m▀\x1b[0m"
        );
    }

    #[test]
    fn equal_halves_draw_a_space() {
        let c = Canvas::new(3, 2, Rgb(9, 9, 9));
        let line = &c.to_lines(&truecolor())[0];
        assert!(!line.contains('▀'));
        assert_eq!(line, "\x1b[48;2;9;9;9m   \x1b[0m");
    }

    #[test]
    fn ascii_mode_averages_halves_into_bg_space() {
        let mut c = Canvas::new(1, 2, Rgb(0, 0, 0));
        c.set(0, 0, Rgb(255, 0, 0));
        c.set(0, 1, Rgb(0, 0, 255));
        let painter = Painter::new(ColorMode::TrueColor, false);
        assert_eq!(c.to_lines(&painter)[0], "\x1b[48;2;127;0;127m \x1b[0m");
    }

    #[test]
    fn overlay_at_reads_back_the_placed_glyph() {
        let mut c = Canvas::new(3, 2, Rgb(0, 0, 0));
        c.put_text(0, 1, "A", &[Rgb(1, 2, 3)]);
        assert_eq!(c.overlay_at(0, 1), Some(("A", Rgb(1, 2, 3))));
        assert_eq!(c.overlay_at(0, 0), None);
    }

    #[test]
    fn overlay_text_darkens_backdrop() {
        let mut c = Canvas::new(1, 2, Rgb(200, 200, 200));
        c.put_text(0, 0, "A", &[Rgb(1, 2, 3)]);
        assert_eq!(
            c.to_lines(&truecolor())[0],
            "\x1b[48;2;100;100;100m\x1b[38;2;1;2;3mA\x1b[0m"
        );
    }

    #[test]
    fn skips_repeated_color_codes() {
        let mut c = Canvas::new(3, 2, Rgb(0, 0, 255));
        for x in 0..3 {
            c.set(x, 0, Rgb(255, 0, 0));
        }
        let line = &c.to_lines(&truecolor())[0];
        assert_eq!(line.matches("48;2").count(), 1);
        assert_eq!(line.matches("38;2").count(), 1);
        assert_eq!(line.matches('▀').count(), 3);
    }

    #[test]
    fn ignores_out_of_range_writes() {
        let mut c = Canvas::new(2, 2, Rgb(0, 0, 0));
        c.set(5, 5, Rgb(1, 1, 1));
        c.blend(5, 5, Rgb(1, 1, 1), 0.5);
        assert_eq!(c.get(1, 1), Rgb(0, 0, 0));
    }

    #[test]
    fn blends_toward_the_color() {
        let mut c = Canvas::new(1, 2, Rgb(0, 0, 0));
        c.blend(0, 0, Rgb(200, 100, 50), 0.5);
        assert_eq!(c.get(0, 0), Rgb(100, 50, 25));
    }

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

    #[test]
    fn wide_text_keeps_the_row_width() {
        let mut c = Canvas::new(6, 2, Rgb(0, 0, 0));
        c.put_text(0, 1, "日本", &[Rgb(1, 2, 3)]);
        let visible = visible_text(&c.to_lines(&truecolor())[0]);
        assert_eq!(crate::text::width(&visible), 6);
        assert_eq!(visible, " 日本 ");
    }

    #[test]
    fn combining_mark_does_not_shift_later_cells() {
        let mut c = Canvas::new(4, 2, Rgb(0, 0, 0));
        c.put_text(0, 0, "e\u{301}x", &[Rgb(1, 2, 3)]);
        let visible = visible_text(&c.to_lines(&truecolor())[0]);
        assert_eq!(visible, "e\u{301}x  ");
    }

    #[test]
    fn wide_glyph_on_the_last_column_is_dropped() {
        let mut c = Canvas::new(2, 2, Rgb(0, 0, 0));
        c.put_text(0, 0, "a日", &[Rgb(1, 2, 3)]);
        let visible = visible_text(&c.to_lines(&truecolor())[0]);
        assert_eq!(crate::text::width(&visible), 2);
    }

    #[test]
    fn gradient_follows_cell_offset() {
        let mut c = Canvas::new(4, 2, Rgb(0, 0, 0));
        c.put_text(0, 0, "日ab", &[Rgb(0, 0, 0), Rgb(30, 30, 30)]);
        let line = &c.to_lines(&truecolor())[0];
        assert!(line.contains("38;2;20;20;20ma"));
    }
}
