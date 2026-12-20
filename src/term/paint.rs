use std::borrow::Cow;

use crate::color::{Rgb, ansi16, xterm256};
use crate::term::ColorMode;

pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";

#[derive(Clone, Copy, Debug)]
pub struct Painter {
    mode: ColorMode,
    unicode: bool,
}

fn ascii_glyph(glyph: char) -> char {
    match glyph {
        '▌' | '┃' => '|',
        '▸' | '▶' | '◢' | '›' => '>',
        '◆' => '*',
        '·' => '-',
        '✓' => '+',
        '✗' | '✖' => 'x',
        '━' => '=',
        '█' | '▓' => '#',
        '░' => '.',
        '▒' => ':',
        '↑' => '^',
        '↓' => 'v',
        _ => '?',
    }
}

impl Painter {
    pub fn new(mode: ColorMode, unicode: bool) -> Painter {
        Painter { mode, unicode }
    }

    pub fn is_unicode(&self) -> bool {
        self.unicode
    }

    fn paint(&self, layer: u8, color: Rgb) -> String {
        match self.mode {
            ColorMode::TrueColor => format!("\x1b[{layer};2;{};{};{}m", color.0, color.1, color.2),
            ColorMode::Palette256 => format!("\x1b[{layer};5;{}m", xterm256(color)),
            ColorMode::Palette16 => {
                let index = ansi16(color);
                let bright_shift = if index >= 8 { 52 } else { 0 };
                format!("\x1b[{}m", layer - 8 + index + bright_shift)
            }
        }
    }

    pub fn fg(&self, color: Rgb) -> String {
        self.paint(38, color)
    }

    pub fn bg(&self, color: Rgb) -> String {
        self.paint(48, color)
    }

    pub fn plain<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.unicode || text.is_ascii() {
            return Cow::Borrowed(text);
        }
        Cow::Owned(text.chars().map(translate_char).collect())
    }
}

fn translate_char(glyph: char) -> String {
    if glyph.is_ascii() || glyph.is_alphanumeric() {
        return glyph.to_string();
    }
    if glyph == '…' {
        return "...".to_string();
    }
    ascii_glyph(glyph).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::term::ColorMode;

    #[test]
    fn paints_per_mode() {
        let pink = Rgb(255, 42, 109);
        assert_eq!(
            Painter::new(ColorMode::TrueColor, true).fg(pink),
            "\x1b[38;2;255;42;109m"
        );
        assert_eq!(
            Painter::new(ColorMode::Palette256, true).bg(pink),
            "\x1b[48;5;197m"
        );
        assert_eq!(
            Painter::new(ColorMode::Palette16, true).fg(pink),
            "\x1b[91m"
        );
        assert_eq!(
            Painter::new(ColorMode::Palette16, true).bg(Rgb(26, 21, 40)),
            "\x1b[40m"
        );
    }

    #[test]
    fn plain_maps_glyphs() {
        assert_eq!(
            Painter::new(ColorMode::Palette16, false).plain("▶ a·b…★"),
            "> a-b...?"
        );
        assert_eq!(
            Painter::new(ColorMode::Palette16, false).plain("Ağalibeyli ŞÜÖÇİı é"),
            "Ağalibeyli ŞÜÖÇİı é"
        );
        assert_eq!(
            Painter::new(ColorMode::Palette16, true).plain("▶ a·b…★"),
            "▶ a·b…★"
        );
    }
}
