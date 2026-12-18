use std::collections::HashMap;

use crate::color::{Rgb, mix, ramp};
use crate::term::{Painter, RESET};

const BLACK: Rgb = Rgb(0, 0, 0);

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<Rgb>,
    overlay: HashMap<(usize, usize), (char, Rgb)>,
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

    pub fn put_text(&mut self, row: usize, col: usize, text: &str, stops: &[Rgb]) {
        let last = text.chars().count().saturating_sub(1).max(1) as f32;
        for (index, glyph) in text.chars().enumerate() {
            let color = ramp(stops, index as f32 / last);
            self.overlay.insert((row, col + index), (glyph, color));
        }
    }

    fn cell_at(&self, painter: &Painter, row: usize, x: usize) -> (char, Rgb, Rgb) {
        let top = self.get(x, 2 * row);
        let bottom = self.get(x, 2 * row + 1);
        if let Some(&(glyph, color)) = self.overlay.get(&(row, x)) {
            return (glyph, color, mix(mix(top, bottom, 0.5), BLACK, 0.5));
        }
        if !painter.is_unicode() {
            return (' ', top, mix(top, bottom, 0.5));
        }
        if top == bottom {
            return (' ', top, bottom);
        }
        ('▀', top, bottom)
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
                if glyph != ' ' && current_fg != Some(fg) {
                    line.push_str(&painter.fg(fg));
                    current_fg = Some(fg);
                }
                line.push(glyph);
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
}
