use jiff::Zoned;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::chats::Chat;
use crate::color::Rgb;
use crate::features::intro::greeting;
use crate::scene::{Frame, ImageSet, Scene, logo_cells};
use crate::skin::{Colors, Skin, Tint};
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::Line;

use super::limits_line::{LimitsView, push_limits};
use super::render::pick_bar_color;

fn find_most_active(chats: &[Chat]) -> Option<&str> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for chat in chats {
        match counts.iter_mut().find(|(leaf, _)| *leaf == chat.leaf) {
            Some(entry) => entry.1 += 1,
            None => counts.push((&chat.leaf, 1)),
        }
    }
    counts
        .iter()
        .rev()
        .max_by_key(|(_, count)| *count)
        .map(|(leaf, _)| *leaf)
}

fn count_today(chats: &[Chat], today: Date) -> usize {
    let zone = TimeZone::system();
    chats
        .iter()
        .filter_map(|chat| jiff::Timestamp::from_millisecond(chat.ts_ms).ok())
        .filter(|stamp| stamp.to_zoned(zone.clone()).date() == today)
        .count()
}

fn space_title_letters(title: &str) -> String {
    let letters: Vec<String> = title.chars().map(String::from).collect();
    letters.join(" ")
}

fn describe_stats<'a>(
    chats: &'a [Chat],
    today: Date,
    separator: &str,
) -> (String, Option<&'a str>) {
    let Some(top) = find_most_active(chats) else {
        let empty =
            format!("no chats yet  {separator}  type a folder below to start your first one");
        return (empty, None);
    };
    let counts = format!(
        "{} chats  {separator}  {} today  {separator}  most active: ",
        chats.len(),
        count_today(chats, today)
    );
    (counts, Some(top))
}

struct Brand {
    logo: Vec<String>,
    logo_w: usize,
    text: String,
}

impl Brand {
    fn width(&self) -> usize {
        let gap = match self.logo.is_empty() {
            true => 0,
            false => 2,
        };
        self.logo_w + gap + text::width(&self.text)
    }

    fn first_logo_row(&self) -> usize {
        8usize.saturating_sub(self.logo.len()).min(2)
    }

    fn text_row(&self) -> usize {
        match self.logo.is_empty() {
            true => 4,
            false => self.first_logo_row() + self.logo.len().min(8) / 2,
        }
    }
}

fn build_brand(skin: &Skin, images: &ImageSet, painter: &Painter) -> Brand {
    let tint: &[Rgb] = match skin.logo.tint {
        Tint::Neon => &skin.colors.neon,
        Tint::None => &[],
    };
    let logo = images
        .logo
        .as_ref()
        .map(|sprite| logo_cells(sprite, tint, skin.colors.background, painter))
        .unwrap_or_default();
    let logo_w = match logo.is_empty() {
        true => 0,
        false => images.logo.as_ref().map_or(0, |sprite| sprite.w),
    };
    Brand {
        logo,
        logo_w,
        text: skin.text.brand.clone(),
    }
}

fn draw_brand_row(line: &mut Line, brand: &Brand, row: usize, skin: &Skin) {
    let logo_row = row.checked_sub(brand.first_logo_row());
    let cells = logo_row.and_then(|index| brand.logo.get(index));
    let start = line.count_used_cells();
    if let Some(cells) = cells {
        line.push_painted(cells);
    }
    line.pad_to(start + brand.logo_w);
    if row != brand.text_row() {
        return;
    }
    if !brand.logo.is_empty() {
        line.push("", "  ");
    }
    line.push_gradient(BOLD, &brand.text, &skin.colors.neon);
}

fn push_stats(line: &mut Line, painter: &Painter, colors: &Colors, stats: &str, top: Option<&str>) {
    line.push(&painter.fg(colors.dim), stats);
    let Some(top) = top else {
        return;
    };
    line.push(&painter.fg(pick_bar_color(colors, top)), top);
}

fn render_thumbnail(skin: &Skin, images: &ImageSet, painter: &Painter) -> Vec<String> {
    let hidden_title = Frame {
        title_alpha: vec![0.0; skin.text.title_letter_count().max(1)],
        ..Frame::at(2.0)
    };
    Scene::new(skin, 34, 8)
        .render(skin, images, &hidden_title)
        .to_lines(painter)
}

#[allow(clippy::too_many_arguments)]
pub fn header_lines(
    chats: &[Chat],
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    width: usize,
    name: &str,
    hour: u8,
    today: Date,
) -> Vec<String> {
    header_lines_with_limits(
        chats,
        skin,
        images,
        painter,
        width,
        name,
        hour,
        today,
        &LimitsView::default(),
    )
}

fn push_companion(
    line: &mut Line,
    cells: usize,
    view: &LimitsView,
    colors: &Colors,
    painter: &Painter,
) {
    let Some((face, words)) = &view.companion else {
        return;
    };
    let words_w = cells.saturating_sub(text::width(face) + 1);
    line.push_within(&painter.fg(colors.accent), face, cells);
    line.push_within(&painter.fg(colors.dim), &format!(" {words}"), words_w + 1);
}

#[allow(clippy::too_many_arguments)]
pub fn header_lines_with_limits(
    chats: &[Chat],
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    width: usize,
    name: &str,
    hour: u8,
    today: Date,
    limits: &LimitsView,
) -> Vec<String> {
    let colors = &skin.colors;
    let title = space_title_letters(&skin.text.title_joined());
    let greet = greeting(&skin.text, name, hour);
    let (stats, top) = describe_stats(chats, today, &painter.glyph(Mark::Separator));
    let stats_w = text::width(&stats) + top.map_or(0, text::width);
    let text_w = [text::width(&title), text::width(&greet), stats_w]
        .into_iter()
        .max()
        .unwrap_or(0);
    let has_art = width >= 34 + 3 + 12;
    let text_x = match has_art {
        true => 37,
        false => 0,
    };
    let art = match has_art {
        true => render_thumbnail(skin, images, painter),
        false => Vec::new(),
    };
    let brand = build_brand(skin, images, painter);
    let has_brand = has_art && width >= text_x + text_w + 2 + brand.width();
    let brand_x = width.saturating_sub(brand.width());
    let limits_w = match has_brand {
        true => brand_x.saturating_sub(text_x + 2),
        false => width.saturating_sub(text_x),
    };
    let now = Zoned::now();
    (0..8)
        .map(|row| {
            let mut line = Line::new(painter, width);
            if let Some(cells) = art.get(row) {
                line.push_painted(cells);
                line.pad_to(text_x);
            }
            match row {
                2 => line.push_gradient(BOLD, &title, &colors.neon),
                4 => line.push(&painter.fg(colors.text), &greet),
                5 => push_stats(&mut line, painter, colors, &stats, top),
                6 => push_limits(&mut line, limits_w, limits, &now, colors, painter),
                7 => push_companion(&mut line, limits_w, limits, colors, painter),
                _ => {}
            }
            if has_brand {
                line.pad_to(brand_x);
                draw_brand_row(&mut line, &brand, row, skin);
            }
            line.finish()
        })
        .collect()
}
