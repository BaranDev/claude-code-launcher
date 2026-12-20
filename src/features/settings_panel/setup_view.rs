use super::setup_rows::{RowValue, SetupModel, SetupRow, list_default_hints};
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
    pub is_update_check: bool,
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

fn describe_switch(colors: &Colors, is_unicode: bool, is_on: bool) -> (String, Rgb) {
    match (is_on, is_unicode) {
        (true, true) => ("● on".to_string(), colors.label),
        (false, true) => ("○ off".to_string(), colors.dim),
        (true, false) => ("[x] on".to_string(), colors.label),
        (false, false) => ("[ ] off".to_string(), colors.dim),
    }
}

fn describe_tab_status(colors: &Colors, is_unicode: bool, choice: TabStatus) -> (String, Rgb) {
    let (glyph, ascii, name, color) = match choice {
        TabStatus::Launcher => ("◐", "[~]", "launcher chats", colors.label),
        TabStatus::Everywhere => ("●", "[x]", "every Claude chat", colors.label),
        TabStatus::Off => ("○", "[ ]", "off", colors.dim),
    };
    let mark = match is_unicode {
        true => glyph,
        false => ascii,
    };
    (format!("{mark} {name}"), color)
}

fn describe_value(colors: &Colors, is_unicode: bool, value: &RowValue) -> (String, Rgb) {
    match value {
        RowValue::Switch(is_on) => describe_switch(colors, is_unicode, *is_on),
        RowValue::Tab(choice) => describe_tab_status(colors, is_unicode, *choice),
        RowValue::Locked => ("locked".to_string(), colors.dim),
        RowValue::Button => ("enter".to_string(), colors.dim),
        RowValue::Choice(name) => {
            let arrows = match is_unicode {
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
        SetupRow::Skin => (RowValue::Choice(source.skin.to_string()), Vec::new(), None),
        SetupRow::AutoUpdate => (
            RowValue::Switch(source.is_update_check),
            list_default_hints(row),
            None,
        ),
        SetupRow::CheckNow | SetupRow::WhatsNew => (RowValue::Button, Vec::new(), None),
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
    let (state, state_color) = describe_value(colors, painter.is_unicode(), &value);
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
        SetupRow::Ccl
        | SetupRow::Profile
        | SetupRow::TabStatus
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
