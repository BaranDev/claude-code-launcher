use std::str::Chars;

use crate::color::{Rgb, ramp};
use crate::term::{Painter, RESET};
use crate::text;

fn shrink_to_cells(mut fitted: String, cells: usize) -> String {
    while text::width(&fitted) > cells {
        fitted.pop();
    }
    fitted
}

fn fit_text(painter: &Painter, text: &str, cells: usize) -> String {
    let safe = text::remove_control_chars(text);
    let plain = painter.plain(&safe);
    if text::width(&plain) <= cells {
        return plain.into_owned();
    }
    if cells < 3 {
        return shrink_to_cells(text::take_cells(&plain, cells), cells);
    }
    if painter.is_unicode() {
        return shrink_to_cells(text::clip(&plain, cells), cells);
    }
    let kept = shrink_to_cells(text::take_cells(&plain, cells - 3), cells - 3);
    format!("{kept}...")
}

fn count_kept_chars(painter: &Painter, text: &str, fitted: &str, cells: usize) -> usize {
    let count = fitted.chars().count();
    let is_clipped = text::width(&painter.plain(&text::remove_control_chars(text))) > cells;
    let ellipsis = match (is_clipped, painter.is_unicode()) {
        (false, _) => "",
        (true, true) => "…",
        (true, false) => "...",
    };
    match fitted.ends_with(ellipsis) {
        true => count - ellipsis.chars().count(),
        false => count,
    }
}

fn is_marked_at(index: usize, kept: usize, letters: &[usize]) -> bool {
    index < kept && letters.contains(&index)
}

fn copy_escape_sequence(glyphs: &mut Chars, clipped: &mut String) {
    for code in glyphs.by_ref() {
        clipped.push(code);
        if code.is_ascii_alphabetic() {
            return;
        }
    }
}

fn clip_painted(painted: &str, cells: usize) -> (String, usize) {
    let mut clipped = String::with_capacity(painted.len());
    let mut used = 0;
    let mut glyphs = painted.chars();
    while let Some(glyph) = glyphs.next() {
        if glyph == '\x1b' {
            clipped.push(glyph);
            copy_escape_sequence(&mut glyphs, &mut clipped);
            continue;
        }
        let glyph_width = text::char_width(glyph);
        if used + glyph_width > cells {
            break;
        }
        used += glyph_width;
        clipped.push(glyph);
    }
    clipped.push_str(RESET);
    (clipped, used)
}

pub struct Line<'a> {
    painter: &'a Painter,
    out: String,
    used: usize,
    pub(super) width: usize,
    base: String,
}

impl<'a> Line<'a> {
    pub fn new(painter: &'a Painter, width: usize) -> Line<'a> {
        Line {
            painter,
            out: String::new(),
            used: 0,
            width,
            base: String::new(),
        }
    }

    pub fn on_background(mut self, color: Rgb) -> Line<'a> {
        self.base = self.painter.bg(color);
        self
    }

    pub fn count_used_cells(&self) -> usize {
        self.used
    }

    pub fn count_free_cells(&self) -> usize {
        self.width.saturating_sub(self.used)
    }

    pub fn push(&mut self, style: &str, text: &str) {
        self.push_within(style, text, self.count_free_cells());
    }

    pub fn push_within(&mut self, style: &str, text: &str, cells: usize) {
        let fitted = fit_text(self.painter, text, cells.min(self.count_free_cells()));
        if fitted.is_empty() {
            return;
        }
        self.used += text::width(&fitted);
        self.out.push_str(&self.base);
        self.out.push_str(style);
        self.out.push_str(&fitted);
        self.out.push_str(RESET);
    }

    pub fn push_marked(&mut self, styles: [&str; 2], text: &str, letters: &[usize], cells: usize) {
        let cells = cells.min(self.count_free_cells());
        let fitted = fit_text(self.painter, text, cells);
        let kept = count_kept_chars(self.painter, text, &fitted, cells);
        let glyphs: Vec<char> = fitted.chars().collect();
        let mut start = 0;
        while start < glyphs.len() {
            let is_marked = is_marked_at(start, kept, letters);
            let end = (start..glyphs.len())
                .find(|&at| is_marked_at(at, kept, letters) != is_marked)
                .unwrap_or(glyphs.len());
            let run: String = glyphs[start..end].iter().collect();
            self.out.push_str(&self.base);
            self.out.push_str(styles[usize::from(is_marked)]);
            self.out.push_str(&run);
            self.out.push_str(RESET);
            start = end;
        }
        self.used += text::width(&fitted);
    }

    pub fn push_gradient(&mut self, style: &str, text: &str, stops: &[Rgb]) {
        self.push_gradient_within(style, text, stops, self.count_free_cells());
    }

    pub fn push_gradient_within(&mut self, style: &str, text: &str, stops: &[Rgb], cells: usize) {
        let fitted = fit_text(self.painter, text, cells.min(self.count_free_cells()));
        if fitted.is_empty() {
            return;
        }
        let last = fitted.chars().count().saturating_sub(1).max(1) as f32;
        self.used += text::width(&fitted);
        self.out.push_str(&self.base);
        self.out.push_str(style);
        for (index, glyph) in fitted.chars().enumerate() {
            if text::char_width(glyph) > 0 {
                self.out
                    .push_str(&self.painter.fg(ramp(stops, index as f32 / last)));
            }
            self.out.push(glyph);
        }
        self.out.push_str(RESET);
    }

    pub fn push_painted(&mut self, painted: &str) {
        let (clipped, used) = clip_painted(painted, self.count_free_cells());
        self.used += used;
        self.out.push_str(&clipped);
    }

    pub fn pad_to(&mut self, column: usize) {
        let spaces = column.min(self.width).saturating_sub(self.used);
        if spaces == 0 {
            return;
        }
        self.used += spaces;
        self.out.push_str(&self.base);
        self.out.push_str(&" ".repeat(spaces));
        self.out.push_str(RESET);
    }

    pub fn finish(mut self) -> String {
        self.pad_to(self.width);
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::ColorMode;

    fn unicode() -> Painter {
        Painter::new(ColorMode::TrueColor, true)
    }

    fn ascii() -> Painter {
        Painter::new(ColorMode::Palette16, false)
    }

    #[test]
    fn fits_text_to_any_width() {
        assert_eq!(fit_text(&unicode(), "hello world", 6), "hello…");
        assert_eq!(fit_text(&ascii(), "hello world", 6), "hel...");
        assert_eq!(fit_text(&unicode(), "hello", 2), "he");
        assert_eq!(fit_text(&unicode(), "hello", 0), "");
        assert_eq!(fit_text(&ascii(), "▶ ğ☺", 9), "> ğ?");
        assert_eq!(fit_text(&unicode(), "a\x1bb", 9), "a b");
    }

    #[test]
    fn clips_painted_text_and_keeps_escapes() {
        let (clipped, used) = clip_painted("\x1b[38;2;1;2;3mabc\x1b[0mdef", 4);
        assert_eq!(used, 4);
        assert_eq!(clipped, format!("\x1b[38;2;1;2;3mabc\x1b[0md{RESET}"));
    }

    #[test]
    fn finish_pads_to_the_width() {
        let painter = unicode();
        let mut line = Line::new(&painter, 6);
        line.push("", "ab");
        assert_eq!(line.count_free_cells(), 4);
        assert_eq!(line.finish(), format!("ab{RESET}    {RESET}"));
    }

    #[test]
    fn gradient_keeps_zero_width_marks_with_their_base() {
        let painter = unicode();
        let mut line = Line::new(&painter, 10);
        line.push_gradient("", "❤\u{FE0F}e\u{301}x", &[Rgb(255, 0, 0), Rgb(0, 0, 255)]);
        let raw = line.finish();
        assert!(raw.contains("❤\u{FE0F}"), "{raw:?}");
        assert!(raw.contains("e\u{301}"), "{raw:?}");
    }

    #[test]
    fn marked_letters_take_the_second_style() {
        let painter = unicode();
        let mut line = Line::new(&painter, 4);
        line.push_marked(["<p>", "<m>"], "abcd", &[1, 2], 4);
        assert_eq!(line.finish(), format!("<p>a{RESET}<m>bc{RESET}<p>d{RESET}"));
    }

    #[test]
    fn format_chars_become_blanks_and_keep_the_marks_aligned() {
        let painter = unicode();
        let mut line = Line::new(&painter, 4);
        line.push_marked(["<p>", "<m>"], "a\u{202e}bc", &[2], 4);
        assert_eq!(line.finish(), format!("<p>a {RESET}<m>b{RESET}<p>c{RESET}"));
    }

    #[test]
    fn zwj_emoji_title_renders_intact() {
        let painter = unicode();
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let mut line = Line::new(&painter, 12);
        line.push("", family);
        assert!(line.finish().contains(family));
    }

    #[test]
    fn marked_text_clips_with_an_unmarked_ellipsis() {
        let painter = unicode();
        let mut line = Line::new(&painter, 9);
        line.push_marked(["<p>", "<m>"], "abcdef", &[1, 3, 4, 5], 4);
        assert_eq!(line.count_used_cells(), 4);
        assert!(
            line.finish()
                .starts_with(&format!("<p>a{RESET}<m>b{RESET}<p>c…{RESET}"))
        );
        let ascii = ascii();
        let mut plain = Line::new(&ascii, 5);
        plain.push_marked(["<p>", "<m>"], "abcdef", &[1, 2], 5);
        assert_eq!(
            plain.finish(),
            format!("<p>a{RESET}<m>b{RESET}<p>...{RESET}")
        );
    }

    #[test]
    fn never_grows_past_the_width() {
        let painter = unicode();
        let mut line = Line::new(&painter, 3);
        line.push("", "日本語");
        line.push("", "x");
        line.pad_to(10);
        assert_eq!(line.count_used_cells(), 3);
    }
}
