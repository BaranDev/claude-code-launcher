use jiff::Zoned;
use jiff::civil::Date;

use crate::account::limits::{LimitWindow, describe_reset};
use crate::chats::{Chat, format_size};
use crate::features::intro::greeting;
use crate::scene::ImageSet;
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Painter};
use crate::ui::Line;

use super::header::{build_brand, count_today, draw_brand_row, render_thumbnail};
use super::limits_line::{LimitsView, build_bar, push_limits};

fn capitalize(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn push_news(
    line: &mut Line,
    chats: &[Chat],
    today: Date,
    view: &LimitsView,
    look: (&Colors, &Painter),
) {
    let (colors, painter) = look;
    if let Some(name) = &view.waiting {
        let words = " is waiting for your answer";
        let name_cells = line.count_free_cells().saturating_sub(words.len());
        let style = format!("{}{BOLD}", painter.fg(colors.text));
        line.push_within(&style, name, name_cells);
        line.push(&painter.fg(colors.accent), words);
        return;
    }
    let news = match (chats.len(), count_today(chats, today)) {
        (0, _) => "Pick a folder below to start your first chat".to_string(),
        (1, _) => "You have 1 chat".to_string(),
        (all, 0) => format!("You have {all} chats"),
        (all, today) => format!("You have {all} chats, {today} from today"),
    };
    line.push(&painter.fg(colors.text), &news);
    let size = format!(", {}", format_size(view.chats_bytes));
    if !chats.is_empty() && view.chats_bytes > 0 && line.count_free_cells() >= size.len() {
        line.push(&painter.fg(colors.text), &size);
    }
}

fn push_window(
    line: &mut Line,
    (name, window): (&str, Option<LimitWindow>),
    now: &Zoned,
    (colors, painter): (&Colors, &Painter),
) {
    let Some(window) = window else {
        return;
    };
    let strong = match window.used_percent >= 80 {
        true => painter.fg(colors.accent),
        false => painter.fg(colors.label),
    };
    let has_bar = line.count_free_cells()
        >= "Used in 5 hours  ━━━━━━━━━━  100%  resets Sat 12:00am"
            .chars()
            .count();
    line.push(&painter.fg(colors.dim), &format!("{name:<17}"));
    if has_bar {
        let (full, empty) = build_bar(window.used_percent, painter);
        line.push(&strong, &full);
        line.push(&painter.fg(colors.border_footer), &format!("{empty}  "));
    }
    line.push(
        &painter.fg(colors.text),
        &format!("{:>3}%", window.used_percent),
    );
    let Some(resets) = window.resets_ms.and_then(|at| describe_reset(at, now)) else {
        return;
    };
    let resets = format!("  resets {resets}");
    if line.count_free_cells() >= resets.len() {
        line.push(&painter.fg(colors.dim), &resets);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn manager_header_lines(
    chats: &[Chat],
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    width: usize,
    name: &str,
    hour: u8,
    today: Date,
    view: &LimitsView,
) -> Vec<String> {
    let look = (&skin.colors, painter);
    let has_art = width >= 34 + 4 + 40;
    let text_x = if has_art { 38 } else { 3 };
    let art = match has_art {
        true => render_thumbnail(skin, images, painter),
        false => Vec::new(),
    };
    let brand = build_brand(skin, images, painter);
    let has_brand = has_art && width >= text_x + 58 + brand.width();
    let brand_x = width.saturating_sub(brand.width() + 1);
    let room = match has_brand {
        true => brand_x - text_x - 2,
        false => width.saturating_sub(text_x),
    };
    let now = Zoned::now();
    let greet = capitalize(&greeting(&skin.text, name, hour));
    (0..8)
        .map(|row| {
            let mut line = Line::new(painter, width);
            if let Some(cells) = art.get(row) {
                line.push_painted(cells);
            }
            line.pad_to(text_x);
            let mut words = Line::new(painter, room);
            match (row, view.spinner.is_some()) {
                (1, _) => {
                    words.push(&format!("{}{BOLD}", painter.fg(skin.colors.accent)), &greet);
                    words.push(&painter.fg(skin.colors.dim), &format!("   {}", view.email));
                }
                (3, _) => push_news(&mut words, chats, today, view, look),
                (5, true) => push_limits(&mut words, room, view, &now, &skin.colors, painter),
                (5, false) => {
                    push_window(
                        &mut words,
                        ("Used in 5 hours", view.limits.five_hour),
                        &now,
                        look,
                    );
                }
                (6, false) => {
                    push_window(
                        &mut words,
                        ("Used this week", view.limits.seven_day),
                        &now,
                        look,
                    );
                }
                _ => {}
            }
            line.push_painted(&words.finish());
            if has_brand {
                line.pad_to(brand_x);
                draw_brand_row(&mut line, &brand, row, skin);
            }
            line.finish()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::ColorMode;

    #[test]
    fn the_total_chat_size_shows_once_it_is_known_and_where_it_fits() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = Colors::default();
        let draw = |room: usize, chats_bytes: u64, chats: &[Chat]| {
            let mut line = Line::new(&painter, room);
            let view = LimitsView {
                chats_bytes,
                ..LimitsView::default()
            };
            let today = Date::constant(2026, 12, 25);
            push_news(&mut line, chats, today, &view, (&colors, &painter));
            line.finish()
        };
        let chats = [Chat::default(), Chat::default()];
        let gigabytes = 3 * 1024 * 1024 * 1024 / 2;
        assert!(draw(60, gigabytes, &chats).contains(", 1.5 GB"));
        assert!(!draw(60, 0, &chats).contains(','));
        assert!(!draw(20, gigabytes, &chats).contains("GB"));
        assert!(!draw(60, gigabytes, &[]).contains("GB"));
    }

    #[test]
    fn a_reset_time_is_shown_whole_or_not_at_all() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = Colors::default();
        let now: Zoned = "2026-12-29T15:00[Europe/Istanbul]".parse().unwrap();
        let resets: Zoned = "2027-01-02T11:30[Europe/Istanbul]".parse().unwrap();
        let window = LimitWindow {
            used_percent: 100,
            resets_ms: Some(resets.timestamp().as_millisecond()),
        };
        let draw = |room: usize| {
            let mut line = Line::new(&painter, room);
            let named = ("Used this week", Some(window));
            push_window(&mut line, named, &now, (&colors, &painter));
            line.finish()
        };
        for room in 21..=70 {
            let text = draw(room);
            assert!(text.contains("100%"), "{room} {text}");
            assert!(!text.contains('…'), "{room} {text}");
            let has_reset = text.contains("resets Sat 11:30am");
            assert_eq!(has_reset, room >= 41, "{room} {text}");
            assert_eq!(text.contains('━'), room >= 53, "{room} {text}");
        }
    }

    #[test]
    fn a_long_chat_name_leaves_room_for_what_it_waits_for() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = Colors::default();
        let view = LimitsView {
            waiting: Some("a chat with a name of about forty cells".to_string()),
            ..LimitsView::default()
        };
        for room in [30, 40, 60] {
            let mut line = Line::new(&painter, room);
            push_news(
                &mut line,
                &[],
                Date::constant(2026, 12, 25),
                &view,
                (&colors, &painter),
            );
            let text = line.finish();
            assert!(
                text.contains(" is waiting for your answer"),
                "{room} {text}"
            );
        }
    }
}
