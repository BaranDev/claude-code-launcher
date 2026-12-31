use std::borrow::Cow;

use crate::color::{Rgb, ansi16, xterm256};
use crate::skin::Glyphs;
use crate::term::ColorMode;

pub const RESET: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Pointer,
    Bar,
    Scrollbar,
    Prompt,
    Detail,
    Marker,
    Separator,
    Ok,
    Fail,
    Error,
    Rule,
    Fill,
    Empty,
    Next,
    ShadeLight,
    ShadeMedium,
    ShadeDark,
    SwitchOn,
    SwitchOff,
    SwitchHalf,
    Success,
    Up,
    Down,
    Star,
    Folder,
    Attention,
}

const MARK_COUNT: usize = 26;

#[derive(Clone, Copy, Debug)]
pub struct Painter {
    mode: ColorMode,
    unicode: bool,
    marks: [char; MARK_COUNT],
}

fn read_marks(glyphs: &Glyphs) -> [char; MARK_COUNT] {
    let fallback = Glyphs::default();
    let pairs = [
        (&glyphs.pointer, &fallback.pointer),
        (&glyphs.bar, &fallback.bar),
        (&glyphs.scrollbar, &fallback.scrollbar),
        (&glyphs.prompt, &fallback.prompt),
        (&glyphs.detail, &fallback.detail),
        (&glyphs.marker, &fallback.marker),
        (&glyphs.separator, &fallback.separator),
        (&glyphs.ok, &fallback.ok),
        (&glyphs.fail, &fallback.fail),
        (&glyphs.error, &fallback.error),
        (&glyphs.rule, &fallback.rule),
        (&glyphs.fill, &fallback.fill),
        (&glyphs.empty, &fallback.empty),
        (&glyphs.next, &fallback.next),
        (&glyphs.shade_light, &fallback.shade_light),
        (&glyphs.shade_medium, &fallback.shade_medium),
        (&glyphs.shade_dark, &fallback.shade_dark),
        (&glyphs.switch_on, &fallback.switch_on),
        (&glyphs.switch_off, &fallback.switch_off),
        (&glyphs.switch_half, &fallback.switch_half),
        (&glyphs.success, &fallback.success),
        (&glyphs.up, &fallback.up),
        (&glyphs.down, &fallback.down),
        (&glyphs.star, &fallback.star),
        (&glyphs.folder, &fallback.folder),
        (&glyphs.attention, &fallback.attention),
    ];
    pairs.map(|(chosen, default)| {
        chosen
            .chars()
            .next()
            .or_else(|| default.chars().next())
            .unwrap_or('?')
    })
}

fn ascii_glyph(glyph: char) -> char {
    match glyph {
        '▌' | '┃' => '|',
        '▸' | '▶' | '◢' | '›' => '>',
        '◆' | '★' => '*',
        '·' => '-',
        '✓' | '▤' => '+',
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
        Painter {
            mode,
            unicode,
            marks: read_marks(&Glyphs::default()),
        }
    }

    pub fn with_glyphs(self, glyphs: &Glyphs) -> Painter {
        match self.unicode {
            true => Painter {
                marks: read_marks(glyphs),
                ..self
            },
            false => self,
        }
    }

    pub fn glyph(&self, mark: Mark) -> String {
        self.marks[mark as usize].to_string()
    }

    pub fn color_mode(&self) -> ColorMode {
        self.mode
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

    fn custom_glyphs() -> Glyphs {
        Glyphs {
            pointer: "➤".to_string(),
            fill: "#".to_string(),
            ..Glyphs::default()
        }
    }

    #[test]
    fn unicode_painter_uses_the_skin_glyphs() {
        let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&custom_glyphs());
        assert_eq!(painter.glyph(Mark::Pointer), "➤");
        assert_eq!(painter.glyph(Mark::Fill), "#");
        assert_eq!(painter.glyph(Mark::Bar), "▌");
    }

    #[test]
    fn new_painter_has_the_default_glyphs() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        assert_eq!(painter.glyph(Mark::Pointer), "▶");
        assert_eq!(painter.glyph(Mark::Down), "↓");
    }

    #[test]
    fn unicode_painter_gives_star_and_folder() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        assert_eq!(painter.glyph(Mark::Star), "★");
        assert_eq!(painter.glyph(Mark::Folder), "▤");
    }

    #[test]
    fn ascii_painter_gives_star_and_folder_fallbacks() {
        let painter = Painter::new(ColorMode::TrueColor, false);
        assert_eq!(painter.plain(&painter.glyph(Mark::Star)), "*");
        assert_eq!(painter.plain(&painter.glyph(Mark::Folder)), "+");
    }

    #[test]
    fn custom_star_glyph_replaces_the_default() {
        let glyphs = Glyphs {
            star: "♥".to_string(),
            ..Glyphs::default()
        };
        let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&glyphs);
        assert_eq!(painter.glyph(Mark::Star), "♥");
    }

    #[test]
    fn ascii_mode_ignores_glyphs() {
        let painter = Painter::new(ColorMode::TrueColor, false).with_glyphs(&custom_glyphs());
        assert_eq!(painter.plain(&painter.glyph(Mark::Pointer)), ">");
        assert_eq!(painter.plain(&painter.glyph(Mark::Fill)), "#");
    }

    #[test]
    fn plain_maps_glyphs() {
        assert_eq!(
            Painter::new(ColorMode::Palette16, false).plain("▶ a·b…★"),
            "> a-b...*"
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
