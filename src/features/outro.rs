use std::time::Duration;

use crate::color::{Rgb, ramp};
use crate::scene::{ImageSet, logo_cells};
use crate::skin::{Skin, Tint};
use crate::term::session::Session;
use crate::term::{BOLD, Caps, ColorMode, Mark, Painter};
use crate::text;
use crate::ui::{Line, Screen};

use super::{Feature, Support};

pub struct Outro;

impl Feature for Outro {
    fn name(&self) -> &'static str {
        "Outro animation"
    }

    fn support(&self, caps: &Caps, size: (usize, usize)) -> Support {
        if size.0 < 60 || size.1 < 20 {
            return Support::Fallback("the logo is hidden in a small terminal".to_string());
        }
        if caps.colors == ColorMode::Palette16 {
            return Support::Fallback("16 colors, gradients are banded".to_string());
        }
        Support::Full
    }
}

const BAR_CELLS: usize = 36;

fn center_column(w: usize, content_width: usize) -> usize {
    w.saturating_sub(content_width) / 2
}

fn tint_stops(skin: &Skin) -> &[Rgb] {
    match skin.logo.tint {
        Tint::Neon => &skin.colors.neon,
        Tint::None => &[],
    }
}

fn put_logo_and_brand(
    screen: &mut Screen,
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    size: (usize, usize),
) {
    let (w, h) = size;
    if w < 60 || h < 20 {
        return;
    }
    if let Some(logo) = &images.logo {
        let cells = logo_cells(logo, tint_stops(skin), skin.colors.background, painter);
        for (offset, row) in cells.into_iter().enumerate() {
            screen.put(w - 23, h - 8 + offset, logo.w, row);
        }
    }
    let brand = text::clip(&skin.text.brand, 10);
    let mut line = Line::new(painter, text::width(&brand));
    line.push_gradient(BOLD, &brand, &skin.colors.neon);
    screen.put_line(w - 11, h - 6, line);
}

fn build_backdrop(
    label: &str,
    title: &str,
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    size: (usize, usize),
) -> Vec<String> {
    let (w, h) = size;
    let mut screen = Screen::new(w, h);
    let label_text = format!("{} {label}", painter.glyph(Mark::Pointer));
    let mut label_line = Line::new(painter, text::width(&label_text));
    label_line.push(&painter.fg(skin.colors.dim), &label_text);
    let label_column = center_column(w, text::width(&label_text));
    screen.put_line(label_column, (h / 2).saturating_sub(2), label_line);
    let title = text::clip(title, w.saturating_sub(8));
    let mut title_line = Line::new(painter, text::width(&title));
    title_line.push_gradient(BOLD, &title, &skin.colors.neon);
    screen.put_line(
        center_column(w, text::width(&title)),
        (h / 2).saturating_sub(1),
        title_line,
    );
    put_logo_and_brand(&mut screen, skin, images, painter, size);
    screen.into_lines()
}

fn build_bar_row(filled: usize, skin: &Skin, painter: &Painter, w: usize) -> String {
    let mut line = Line::new(painter, BAR_CELLS.min(w));
    for index in 0..BAR_CELLS {
        let color = match index < filled {
            true => ramp(&skin.colors.neon, index as f32 / (BAR_CELLS - 1) as f32),
            false => skin.colors.border_footer,
        };
        let glyph = match index < filled {
            true => painter.glyph(Mark::Fill),
            false => painter.glyph(Mark::Empty),
        };
        line.push(&painter.fg(color), &glyph);
    }
    let mut screen = Screen::new(w, 1);
    screen.put_line(center_column(w, BAR_CELLS), 0, line);
    screen.into_lines().remove(0)
}

fn frame_pause(speed: f32) -> Duration {
    Duration::from_micros((11_000.0 / speed.clamp(0.5, 2.0)) as u64)
}

pub fn play_outro(session: &mut Session, label: &str, title: &str, skin: &Skin, images: &ImageSet) {
    let size = session.size();
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let pause = frame_pause(skin.outro.speed);
    let bar_row = size.1 / 2 + 1;
    session.clear();
    let backdrop = build_backdrop(label, title, skin, images, &painter, size);
    session.draw_rows(&backdrop, 0);
    for filled in 0..=BAR_CELLS {
        if bar_row < size.1 {
            let row = build_bar_row(filled, skin, &painter, size.0);
            session.draw_rows(&[row], bar_row);
        }
        std::thread::sleep(pause);
    }
    session.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    fn visible(row: &str) -> String {
        let mut out = String::new();
        let mut chars = row.chars();
        while let Some(glyph) = chars.next() {
            if glyph != '\x1b' {
                out.push(glyph);
                continue;
            }
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        }
        out
    }

    fn painter() -> Painter {
        Painter::new(ColorMode::TrueColor, true)
    }

    #[test]
    fn backdrop_centers_label_and_title() {
        let skin = builtin_skin();
        let rows = build_backdrop(
            "resuming",
            "fix login",
            &skin,
            &ImageSet::default(),
            &painter(),
            (80, 24),
        );
        assert_eq!(rows.len(), 24);
        assert!(visible(&rows[10]).contains("▶ resuming"));
        assert!(visible(&rows[11]).contains("fix login"));
        for row in &rows {
            assert_eq!(text::width(&visible(row)), 80);
        }
    }

    #[test]
    fn label_starts_at_the_centered_column() {
        let skin = builtin_skin();
        let rows = build_backdrop(
            "resuming",
            "t",
            &skin,
            &ImageSet::default(),
            &painter(),
            (80, 24),
        );
        let start = visible(&rows[10]).chars().position(|glyph| glyph == '▶');
        assert_eq!(start, Some(35));
    }

    #[test]
    fn backdrop_shows_brand_only_on_roomy_terminals() {
        let mut skin = builtin_skin();
        skin.text.brand = "Signed".to_string();
        let images = ImageSet::default();
        let roomy = build_backdrop("a", "b", &skin, &images, &painter(), (80, 24));
        assert!(visible(&roomy[18]).contains(&skin.text.brand));
        let small = build_backdrop("a", "b", &skin, &images, &painter(), (59, 24));
        assert!(
            small
                .iter()
                .all(|row| !visible(row).contains(&skin.text.brand))
        );
    }

    #[test]
    fn bar_row_fills_cell_by_cell() {
        let skin = builtin_skin();
        let empty = visible(&build_bar_row(0, &skin, &painter(), 80));
        let half = visible(&build_bar_row(18, &skin, &painter(), 80));
        let full = visible(&build_bar_row(BAR_CELLS, &skin, &painter(), 80));
        assert_eq!(empty.matches('░').count(), BAR_CELLS);
        assert_eq!(half.matches('█').count(), 18);
        assert_eq!(full.matches('█').count(), BAR_CELLS);
        assert_eq!(text::width(&full), 80);
    }

    #[test]
    fn speed_scales_the_pause() {
        assert_eq!(frame_pause(1.0), Duration::from_millis(11));
        assert_eq!(frame_pause(2.0), Duration::from_micros(5500));
        assert_eq!(frame_pause(9.0), frame_pause(2.0));
        assert_eq!(frame_pause(0.1), Duration::from_millis(22));
    }

    #[test]
    fn skin_glyphs_draw_the_bar_and_the_pointer() {
        let (skin, _) = crate::skin::parse_skin(
            "[glyphs]\nfill = \"#\"\nempty = \"-\"\npointer = \">\"\n",
            None,
        );
        let custom = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
        let bar = visible(&build_bar_row(10, &skin, &custom, 80));
        assert_eq!(bar.matches('#').count(), 10);
        assert_eq!(bar.matches('-').count(), BAR_CELLS - 10);
        let rows = build_backdrop("go", "t", &skin, &ImageSet::default(), &custom, (80, 24));
        assert!(visible(&rows[10]).contains("> go"));
        let ascii = Painter::new(ColorMode::TrueColor, false).with_glyphs(&skin.glyphs);
        let plain = visible(&build_bar_row(10, &skin, &ascii, 80));
        assert_eq!(plain.matches('#').count(), 10);
        assert_eq!(plain.matches('.').count(), BAR_CELLS - 10);
    }

    #[test]
    fn tiny_terminals_do_not_panic() {
        let skin = builtin_skin();
        let images = ImageSet::default();
        for w in 0..30 {
            for h in 0..8 {
                build_backdrop(
                    "label",
                    "a long title here",
                    &skin,
                    &images,
                    &painter(),
                    (w, h),
                );
                build_bar_row(10, &skin, &painter(), w);
            }
        }
    }
}
