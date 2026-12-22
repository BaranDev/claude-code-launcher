use jiff::Zoned;

use crate::account::limits::{LimitWindow, UsageLimits, describe_reset};
use crate::skin::Colors;
use crate::term::{Mark, Painter};
use crate::text;
use crate::ui::Line;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Detail {
    Bars,
    Resets,
    Percents,
}

fn build_bar(used_percent: u8, painter: &Painter) -> (String, String) {
    let filled = usize::from(used_percent).div_ceil(10).min(10);
    let (full, empty) = match painter.is_unicode() {
        true => ("━", "─"),
        false => ("#", "-"),
    };
    (full.repeat(filled), empty.repeat(10 - filled))
}

fn list_window_parts(
    name: &str,
    window: LimitWindow,
    detail: Detail,
    now: &Zoned,
    colors: &Colors,
    painter: &Painter,
) -> Vec<(String, String)> {
    let dim = painter.fg(colors.dim);
    let strong = match window.used_percent >= 80 {
        true => painter.fg(colors.accent),
        false => painter.fg(colors.text),
    };
    let mut parts = vec![(dim.clone(), format!("{name} "))];
    if detail == Detail::Bars {
        let (full, empty) = build_bar(window.used_percent, painter);
        parts.push((strong.clone(), full));
        parts.push((dim.clone(), format!("{empty} ")));
    }
    parts.push((strong, format!("{}%", window.used_percent)));
    parts.push((dim.clone(), " used".to_string()));
    let resets = window
        .resets_ms
        .filter(|_| detail != Detail::Percents)
        .and_then(|resets_ms| describe_reset(resets_ms, now));
    if let Some(resets) = resets {
        parts.push((dim, format!(", resets {resets}")));
    }
    parts
}

fn list_parts(
    limits: UsageLimits,
    detail: Detail,
    now: &Zoned,
    colors: &Colors,
    painter: &Painter,
) -> Vec<(String, String)> {
    let windows = [("5h", limits.five_hour), ("7d", limits.seven_day)];
    let shown: Vec<_> = windows
        .into_iter()
        .filter_map(|(name, window)| Some((name, window?)))
        .map(|(name, window)| list_window_parts(name, window, detail, now, colors, painter))
        .collect();
    let gap = (
        painter.fg(colors.dim),
        format!("  {}  ", painter.glyph(Mark::Separator)),
    );
    shown.join(&gap)
}

pub fn push_limits(
    line: &mut Line,
    cells: usize,
    limits: UsageLimits,
    now: &Zoned,
    colors: &Colors,
    painter: &Painter,
) {
    let fitting = [Detail::Bars, Detail::Resets, Detail::Percents]
        .into_iter()
        .map(|detail| list_parts(limits, detail, now, colors, painter))
        .find(|parts| {
            parts
                .iter()
                .map(|(_, part)| text::width(part))
                .sum::<usize>()
                <= cells
        });
    for (style, part) in fitting.unwrap_or_default() {
        line.push(&style, &part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::picker::header_lines_with_limits;
    use crate::features::picker::tests::{sample_chats, visible_text};
    use crate::scene::ImageSet;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    fn window(used_percent: u8, resets_ms: Option<i64>) -> Option<LimitWindow> {
        Some(LimitWindow {
            used_percent,
            resets_ms,
        })
    }

    fn limits_text(limits: UsageLimits, cells: usize, is_unicode: bool) -> String {
        let painter = Painter::new(ColorMode::TrueColor, is_unicode);
        let now: Zoned = "2026-12-22T10:30[UTC]".parse().unwrap();
        let mut line = Line::new(&painter, cells);
        push_limits(
            &mut line,
            cells,
            limits,
            &now,
            &builtin_skin().colors,
            &painter,
        );
        visible_text(&line.finish()).trim_end().to_string()
    }

    fn both() -> UsageLimits {
        let at = |text: &str| {
            let moment: Zoned = text.parse().unwrap();
            Some(moment.timestamp().as_millisecond())
        };
        UsageLimits {
            five_hour: window(19, at("2026-12-22T12:50[UTC]")),
            seven_day: window(86, at("2026-12-25T23:00[UTC]")),
        }
    }

    #[test]
    fn the_line_gets_shorter_when_there_is_less_room() {
        assert_eq!(
            limits_text(both(), 100, true),
            "5h ━━──────── 19% used, resets 12:50pm  ·  7d ━━━━━━━━━─ 86% used, resets Fri 11:00pm"
        );
        assert_eq!(
            limits_text(both(), 70, true),
            "5h 19% used, resets 12:50pm  ·  7d 86% used, resets Fri 11:00pm"
        );
        assert_eq!(limits_text(both(), 30, true), "5h 19% used  ·  7d 86% used");
        assert_eq!(limits_text(both(), 10, true), "");
    }

    #[test]
    fn plain_terminals_get_plain_bars_and_missing_limits_are_left_out() {
        let only_week = UsageLimits {
            five_hour: None,
            seven_day: window(100, None),
        };
        assert_eq!(limits_text(only_week, 60, false), "7d ########## 100% used");
        assert_eq!(limits_text(UsageLimits::default(), 60, true), "");
    }

    #[test]
    fn the_header_shows_the_limits_and_never_grows() {
        let skin = builtin_skin();
        let painter = Painter::new(ColorMode::TrueColor, true);
        let today = jiff::civil::date(2026, 12, 22);
        let limits = UsageLimits {
            five_hour: window(19, None),
            seven_day: window(86, None),
        };
        for width in 1..=200 {
            let lines = header_lines_with_limits(
                &sample_chats(),
                &skin,
                &ImageSet::default(),
                &painter,
                width,
                "Sam",
                10,
                today,
                limits,
            );
            assert_eq!(lines.len(), 8);
            assert!(
                lines
                    .iter()
                    .all(|line| text::width(&visible_text(line)) <= width)
            );
            let has_limits = visible_text(&lines[6]).contains("86% used");
            assert!(has_limits || width < 64, "{width}");
        }
    }
}
