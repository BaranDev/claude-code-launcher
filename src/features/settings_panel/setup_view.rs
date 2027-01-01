use super::setup_rows::{
    RowSummary, RowValue, SetupModel, SetupRow, find_default_hint, find_group_name,
};
use crate::chats::retention::describe_keep_days;
use crate::color::Rgb;
use crate::features::panel::Rows;
use crate::settings::TabStatus;
use crate::skin::{Colors, label_skin};
use crate::term::{Mark, Painter};
use crate::text;

pub struct SetupSource<'a> {
    pub model: &'a SetupModel,
    pub is_animated: bool,
    pub is_chat_skin: bool,
    pub is_update_check: bool,
    pub page_size: usize,
    pub keep_days: i64,
    pub has_usage_limits: bool,
    pub has_new_view: bool,
    pub has_chat_alerts: bool,
    pub has_companion: bool,
    pub missing_for_tabs: Option<&'static str>,
    pub skin: &'a str,
    pub has_skin_page: bool,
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
        RowValue::Button => (find_arrows(painter).1.to_string(), colors.dim),
        RowValue::Page(name) => (format!("{name} {}", find_arrows(painter).1), colors.label),
        RowValue::Choice(name) => {
            let (left, right) = find_arrows(painter);
            (format!("{left} {name} {right}"), colors.label)
        }
    }
}

fn find_arrows(painter: &Painter) -> (&'static str, &'static str) {
    match painter.is_unicode() {
        true => ("‹", "›"),
        false => ("<", ">"),
    }
}

fn read_summary_for(source: &SetupSource, row: SetupRow) -> RowSummary {
    let value = match row {
        SetupRow::Animations => RowValue::Switch(source.is_animated),
        SetupRow::ChatSkin => RowValue::Switch(source.is_chat_skin),
        SetupRow::ChatsPerPage => RowValue::Choice(source.page_size.to_string()),
        SetupRow::KeepChats => RowValue::Choice(describe_keep_days(source.keep_days)),
        SetupRow::UsageLimits => RowValue::Switch(source.has_usage_limits),
        SetupRow::NewView => RowValue::Switch(source.has_new_view),
        SetupRow::Companion => RowValue::Switch(source.has_companion),
        SetupRow::ChatAlerts => RowValue::Switch(source.has_chat_alerts),
        SetupRow::Skin if source.has_skin_page => {
            RowValue::Page(label_skin(source.skin).to_string())
        }
        SetupRow::Skin => RowValue::Choice(label_skin(source.skin).to_string()),
        SetupRow::AutoUpdate => RowValue::Switch(source.is_update_check),
        SetupRow::Accounts
        | SetupRow::Skills
        | SetupRow::Transfer
        | SetupRow::CheckNow
        | SetupRow::Tutorial
        | SetupRow::WhatsNew
        | SetupRow::ReportIssue
        | SetupRow::Privacy => RowValue::Button,
        SetupRow::Ccl | SetupRow::Profile | SetupRow::TabStatus => {
            return source.model.describe_row(row);
        }
    };
    RowSummary {
        value,
        hint: find_default_hint(row).to_string(),
        failure: source
            .missing_for_tabs
            .filter(|_| row == SetupRow::NewView)
            .map(str::to_string),
    }
}

pub fn find_row_hint(source: &SetupSource, list: &[SetupRow], selected: usize) -> String {
    list.get(selected)
        .map(|row| read_summary_for(source, *row).hint)
        .unwrap_or_default()
}

fn find_branch(painter: &Painter, row: SetupRow) -> &'static str {
    match (row, painter.is_unicode()) {
        (SetupRow::ChatAlerts, true) => "├ ",
        (SetupRow::Companion, true) => "└ ",
        (SetupRow::ChatAlerts | SetupRow::Companion, false) => "- ",
        _ => "",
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
    let summary = read_summary_for(source, row);
    let (state, state_color) = describe_value(colors, painter, &summary.value);
    let mut line = rows.start_choice(is_selected);
    let branch = find_branch(painter, row);
    let name = source.model.find_row_label(row);
    let room = name_width - text::width(branch);
    line.push(&rows.style(colors.dim), branch);
    line.push(&rows.style(colors.text), &format!("{name:<room$}    "));
    line.push(&rows.style(state_color), &state);
    rows.push_line(line);
    if let Some(reason) = summary.failure {
        let mark = match painter.is_unicode() {
            true => format!("  {} ", painter.glyph(Mark::Fail)),
            false => "  x ".to_string(),
        };
        rows.push_wrapped(colors.accent, &mark, &reason);
    }
}

fn find_name_width(source: &SetupSource, painter: &Painter, list: &[SetupRow]) -> usize {
    list.iter()
        .map(|row| {
            text::width(find_branch(painter, *row)) + text::width(source.model.find_row_label(*row))
        })
        .max()
        .unwrap_or(0)
}

pub fn push_setup_rows(
    rows: &mut Rows,
    painter: &Painter,
    colors: &Colors,
    source: &SetupSource,
    list: (&[SetupRow], usize),
) {
    let (list, selected) = list;
    let name_width = find_name_width(source, painter, list);
    let mut group = "";
    for (index, row) in list.iter().enumerate() {
        if find_group_name(*row) != group {
            group = find_group_name(*row);
            rows.push_blank();
            rows.push_heading(group);
        }
        push_row(
            rows,
            painter,
            colors,
            source,
            (*row, index == selected, name_width),
        );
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
