use super::Picker;
use super::folders::FolderRow;
use super::render::{pick_age_color, pick_bar_color};
use crate::chats::{Chat, format_age};
use crate::features::details::folder_details_lines;
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Painter};
use crate::text;
use crate::ui::{Line, Rect, Screen};

fn split_leaf(dir: &str) -> (&str, &str) {
    let trimmed = dir.trim_end_matches(['/', '\\']);
    let leaf_start = trimmed.rfind(['/', '\\']).map_or(0, |at| at + 1);
    (&trimmed[..leaf_start], &trimmed[leaf_start..])
}

fn format_chat_count(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "1 chat".to_string(),
        many => format!("{many} chats"),
    }
}

pub(super) fn build_folder_row<'a>(
    painter: &'a Painter,
    colors: &Colors,
    row: &FolderRow,
    is_selected: bool,
    width: usize,
    now_ms: i64,
) -> Line<'a> {
    let mut line = Line::new(painter, width);
    if is_selected {
        line = line.on_background(colors.highlight_bg);
    }
    let (parent, leaf) = split_leaf(&row.dir);
    let pointer = match is_selected {
        true => "▶",
        false => " ",
    };
    let leaf_style = match is_selected {
        true => format!("{}{BOLD}", painter.fg(colors.text)),
        false => painter.fg(colors.text),
    };
    line.push("", " ");
    line.push(&painter.fg(colors.pointer), pointer);
    line.push("", " ");
    line.push(&painter.fg(pick_bar_color(colors, leaf)), "▌");
    line.push("", " ");
    let age = row
        .last_ms
        .map_or(String::new(), |last| format_age(now_ms, last));
    let age_color = row
        .last_ms
        .map_or(colors.dim, |last| pick_age_color(colors, now_ms, last));
    line.push(&painter.fg(age_color), &format!("{age:>4}"));
    line.push("", "  ");
    let count = format_chat_count(row.chats);
    let count_room = text::width(&count) + 2;
    let has_count = !count.is_empty() && line.count_free_cells() > count_room + 12;
    let text_room = match has_count {
        true => line.count_free_cells() - count_room,
        false => line.count_free_cells(),
    };
    line.push_within(&leaf_style, leaf, text_room);
    line.push_within("", "  ", text_room.saturating_sub(line.count_used_cells()));
    line.push_within(
        &painter.fg(colors.dim),
        parent,
        text_room.saturating_sub(line.count_used_cells()),
    );
    if has_count {
        line.pad_to(width - count_room + 1);
        line.push(&painter.fg(colors.dim), &count);
    }
    line
}

pub(super) fn build_folder_line<'a>(
    picker: &Picker,
    colors: &Colors,
    painter: &'a Painter,
    now_ms: i64,
    index: usize,
    width: usize,
) -> Line<'a> {
    let row = picker
        .hits
        .get(index)
        .and_then(|hit| picker.folders.rows.get(hit.index));
    let Some(row) = row else {
        return Line::new(painter, width);
    };
    let is_selected = index == picker.selected;
    build_folder_row(painter, colors, row, is_selected, width, now_ms)
}

pub(super) fn draw_folder_details(
    screen: &mut Screen,
    picker: &Picker,
    chats: &[Chat],
    skin: &Skin,
    painter: &Painter,
    now_ms: i64,
    area: Rect,
) {
    let hit = picker.hits.get(picker.selected);
    let Some(row) = hit.and_then(|hit| picker.folders.rows.get(hit.index)) else {
        return;
    };
    let lines = folder_details_lines(row, chats, area.w, skin, painter, now_ms);
    for (offset, line) in lines.into_iter().take(area.h).enumerate() {
        screen.put(area.x, area.y + offset, area.w, line);
    }
}
