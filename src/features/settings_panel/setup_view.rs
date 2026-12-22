use super::setup_rows::{RowValue, SetupModel, SetupRow, list_default_hints};
use crate::chats::retention::describe_keep_days;
use crate::color::Rgb;
use crate::features::panel::Rows;
use crate::settings::TabStatus;
use crate::skin::Colors;
use crate::term::{Mark, Painter};
use crate::text;
use crate::ui::Line;

pub struct SetupSource<'a> {
    pub model: &'a SetupModel,
    pub is_animated: bool,
    pub is_chat_skin: bool,
    pub is_update_check: bool,
    pub page_size: usize,
    pub keep_days: i64,
    pub has_usage_limits: bool,
    pub has_chat_tabs: bool,
    pub has_chat_alerts: bool,
    pub has_companion: bool,
    pub missing_for_tabs: Option<&'static str>,
    pub skin: &'a str,
}

pub fn start_choice_line<'a>(rows: &mut Rows<'a>, colors: &Colors, is_selected: bool) -> Line<'a> {
    let mut line = rows.start_line();
    if is_selected {
        rows.mark_focus();
        line = line.on_background(colors.highlight_bg);
    }
    let pointer = match is_selected {
        true => rows.glyph(Mark::Next),
        false => " ".to_string(),
    };
    line.push(&rows.style(colors.pointer), &format!("  {pointer} "));
    line
}

fn describe_switch(colors: &Colors, painter: &Painter, is_on: bool) -> (String, Rgb) {
    match (is_on, painter.is_unicode()) {
        (true, true) => (
            format!("{} on", painter.glyph(Mark::SwitchOn)),
            colors.label,
        ),
        (false, true) => (
            format!("{} off", painter.glyph(Mark::SwitchOff)),
            colors.dim,
        ),
        (true, false) => ("[x] on".to_string(), colors.label),
        (false, false) => ("[ ] off".to_string(), colors.dim),
    }
}

fn describe_tab_status(colors: &Colors, painter: &Painter, choice: TabStatus) -> (String, Rgb) {
    let (glyph, ascii, name, color) = match choice {
        TabStatus::Launcher => (Mark::SwitchHalf, "[~]", "launcher chats", colors.label),
        TabStatus::Everywhere => (Mark::SwitchOn, "[x]", "every Claude chat", colors.label),
        TabStatus::Off => (Mark::SwitchOff, "[ ]", "off", colors.dim),
    };
    let mark = match painter.is_unicode() {
        true => painter.glyph(glyph),
        false => ascii.to_string(),
    };
    (format!("{mark} {name}"), color)
}

fn describe_value(colors: &Colors, painter: &Painter, value: &RowValue) -> (String, Rgb) {
    match value {
        RowValue::Switch(is_on) => describe_switch(colors, painter, *is_on),
        RowValue::Tab(choice) => describe_tab_status(colors, painter, *choice),
        RowValue::Locked => ("locked".to_string(), colors.dim),
        RowValue::Button => ("enter".to_string(), colors.dim),
        RowValue::Choice(name) => {
            let arrows = match painter.is_unicode() {
                true => "‹ ›",
                false => "< >",
            };
            (format!("{name}  {arrows}"), colors.label)
        }
    }
}

fn read_summary_for(
    source: &SetupSource,
    row: SetupRow,
) -> (RowValue, Vec<String>, Option<String>) {
    match row {
        SetupRow::Animations => (
            RowValue::Switch(source.is_animated),
            list_default_hints(row),
            None,
        ),
        SetupRow::ChatSkin => (
            RowValue::Switch(source.is_chat_skin),
            list_default_hints(row),
            None,
        ),
        SetupRow::ChatsPerPage => (
            RowValue::Choice(source.page_size.to_string()),
            Vec::new(),
            None,
        ),
        SetupRow::KeepChats => (
            RowValue::Choice(describe_keep_days(source.keep_days)),
            list_default_hints(row),
            None,
        ),
        SetupRow::UsageLimits => (
            RowValue::Switch(source.has_usage_limits),
            list_default_hints(row),
            None,
        ),
        SetupRow::ChatTabs => (
            RowValue::Switch(source.has_chat_tabs),
            list_default_hints(row),
            source.missing_for_tabs.map(str::to_string),
        ),
        SetupRow::Companion => (
            RowValue::Switch(source.has_companion),
            list_default_hints(row),
            None,
        ),
        SetupRow::ChatAlerts => (
            RowValue::Switch(source.has_chat_alerts),
            list_default_hints(row),
            None,
        ),
        SetupRow::Skin => (RowValue::Choice(source.skin.to_string()), Vec::new(), None),
        SetupRow::AutoUpdate => (
            RowValue::Switch(source.is_update_check),
            list_default_hints(row),
            None,
        ),
        SetupRow::CheckNow | SetupRow::WhatsNew | SetupRow::ReportIssue => {
            (RowValue::Button, Vec::new(), None)
        }
        SetupRow::Ccl | SetupRow::Profile | SetupRow::TabStatus => {
            let summary = source.model.describe_row(row);
            (summary.value, summary.hints, summary.failure)
        }
    }
}

fn push_row(
    rows: &mut Rows,
    painter: &Painter,
    colors: &Colors,
    source: &SetupSource,
    placement: (SetupRow, bool, usize),
) {
    let (row, is_selected, name_width) = placement;
    let (value, hints, failure) = read_summary_for(source, row);
    let (state, state_color) = describe_value(colors, painter, &value);
    let mut line = start_choice_line(rows, colors, is_selected);
    let name = source.model.find_row_label(row);
    line.push(&rows.style(colors.text), &format!("{name:<name_width$}  "));
    line.push(&rows.style(state_color), &state);
    rows.push_line(line);
    for hint in hints {
        rows.push_wrapped(colors.dim, "      ", &hint);
    }
    if let Some(reason) = failure {
        let mark = match painter.is_unicode() {
            true => format!("      {} ", painter.glyph(Mark::Fail)),
            false => "      x ".to_string(),
        };
        rows.push_wrapped(colors.accent, &mark, &reason);
    }
}

fn find_name_width(model: &SetupModel, list: &[SetupRow]) -> usize {
    list.iter()
        .map(|row| text::width(model.find_row_label(*row)))
        .max()
        .unwrap_or(0)
}

fn push_group_heading(rows: &mut Rows, row: SetupRow) {
    let title = match row {
        SetupRow::Animations => "IN THE LAUNCHER",
        SetupRow::AutoUpdate => "Updates",
        SetupRow::ReportIssue => "Issues",
        SetupRow::Ccl
        | SetupRow::Profile
        | SetupRow::TabStatus
        | SetupRow::ChatSkin
        | SetupRow::ChatsPerPage
        | SetupRow::KeepChats
        | SetupRow::UsageLimits
        | SetupRow::ChatTabs
        | SetupRow::ChatAlerts
        | SetupRow::Companion
        | SetupRow::Skin
        | SetupRow::CheckNow
        | SetupRow::WhatsNew => return,
    };
    rows.push_blank();
    rows.push_heading(title);
}

pub fn push_setup_rows(
    rows: &mut Rows,
    painter: &Painter,
    colors: &Colors,
    source: &SetupSource,
    list: (&[SetupRow], usize),
) {
    let (list, selected) = list;
    let name_width = find_name_width(source.model, list);
    rows.push_heading("ON THIS COMPUTER");
    for (index, row) in list.iter().enumerate() {
        push_group_heading(rows, *row);
        push_row(
            rows,
            painter,
            colors,
            source,
            (*row, index == selected, name_width),
        );
        if *row == SetupRow::WhatsNew {
            rows.push_text(
                colors.dim,
                &format!("    Version {}", env!("CARGO_PKG_VERSION")),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::{Skin, builtin_skin, parse_skin};
    use crate::term::ColorMode;

    fn painter_for(skin: &Skin, is_unicode: bool) -> Painter {
        Painter::new(ColorMode::TrueColor, is_unicode).with_glyphs(&skin.glyphs)
    }

    #[test]
    fn switch_marks_come_from_the_skin_in_unicode_mode() {
        let colors = builtin_skin().colors;
        let skin = parse_skin(
            "[glyphs]\nswitch_on = \"+\"\nswitch_off = \"-\"\nswitch_half = \"~\"\n",
            None,
        )
        .0;
        let unicode = painter_for(&skin, true);
        assert_eq!(describe_switch(&colors, &unicode, true).0, "+ on");
        assert_eq!(describe_switch(&colors, &unicode, false).0, "- off");
        let half = describe_tab_status(&colors, &unicode, TabStatus::Launcher).0;
        assert_eq!(half, "~ launcher chats");
        let ascii = painter_for(&skin, false);
        assert_eq!(describe_switch(&colors, &ascii, true).0, "[x] on");
        let everywhere = describe_tab_status(&colors, &ascii, TabStatus::Everywhere).0;
        assert_eq!(everywhere, "[x] every Claude chat");
    }

    #[test]
    fn default_switch_marks_equal_today() {
        let colors = builtin_skin().colors;
        let painter = painter_for(&builtin_skin(), true);
        assert_eq!(describe_switch(&colors, &painter, true).0, "● on");
        assert_eq!(describe_switch(&colors, &painter, false).0, "○ off");
    }
}
