use super::Picker;
use super::folders::FolderRow;
use super::render::{pick_age_color, pick_bar_color};
use crate::chats::{Chat, format_age};
use crate::features::details::folder_details_lines;
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{Line, Rect, Screen};

pub(super) fn split_leaf(dir: &str) -> (&str, &str) {
    let trimmed = dir.trim_end_matches(['/', '\\']);
    let leaf_start = trimmed.rfind(['/', '\\']).map_or(0, |at| at + 1);
    (&trimmed[..leaf_start], &trimmed[leaf_start..])
}

pub(super) fn format_chat_count(count: usize) -> String {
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
        true => painter.glyph(Mark::Pointer),
        false => " ".to_string(),
    };
    let leaf_style = match is_selected {
        true => format!("{}{BOLD}", painter.fg(colors.text)),
        false => painter.fg(colors.text),
    };
    line.push("", " ");
    line.push(&painter.fg(colors.pointer), &pointer);
    line.push("", " ");
    line.push(
        &painter.fg(pick_bar_color(colors, leaf)),
        &painter.glyph(Mark::Bar),
    );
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
    let reserved = match has_count {
        true => count_room,
        false => 0,
    };
    line.push_within(
        &leaf_style,
        leaf,
        line.count_free_cells().saturating_sub(reserved),
    );
    line.push_within("", "  ", line.count_free_cells().saturating_sub(reserved));
    line.push_within(
        &painter.fg(colors.dim),
        parent,
        line.count_free_cells().saturating_sub(reserved),
    );
    if has_count {
        line.pad_to(width - count_room + 1);
        line.push(&painter.fg(colors.dim), &count);
    }
    line
}

pub(super) fn pick_list_labels(
    is_folder_view: bool,
    is_directory_view: bool,
    has_chats: bool,
    is_selecting: bool,
) -> (&'static str, &'static str) {
    match (is_folder_view, is_directory_view, has_chats, is_selecting) {
        (true, _, _, _) => (" NEW CHAT ", " FOLDERS "),
        (false, true, true, _) => (" SEARCH ", " BY FOLDER "),
        (false, false, true, true) => (" SEARCH ", " SELECT CHATS "),
        (false, false, true, false) => (" SEARCH ", " RECENT CHATS "),
        (false, _, false, _) => (" NEW CHAT ", " NO CHATS YET "),
    }
}

pub(super) fn pick_ghost_text(has_chats: bool, is_folder_view: bool) -> String {
    if is_folder_view {
        return "pick a folder below, or type a path".to_string();
    }
    if has_chats {
        return "search chats, or type a folder for a new one".to_string();
    }
    let example = match cfg!(windows) {
        true => "D:\\code\\my-project",
        false => "~/code/my-project",
    };
    format!("type a folder path, like {example}")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::picker::tests::{truecolor, visible_text};
    use crate::skin::builtin_skin;

    fn render_row(dir: &str, chats: usize, width: usize) -> String {
        let row = FolderRow {
            dir: dir.to_string(),
            chats,
            last_ms: Some(0),
        };
        let painter = truecolor();
        let colors = builtin_skin().colors;
        let line = build_folder_row(&painter, &colors, &row, false, width, 1000);
        visible_text(&line.finish())
    }

    #[test]
    fn a_parent_path_that_fits_is_not_cut() {
        let shown = render_row("/some/where/work", 8, 60);
        assert!(shown.contains("work  /some/where/"), "{shown}");
        assert!(!shown.contains('…'));
        assert!(shown.trim_end().ends_with("8 chats"));
    }

    #[test]
    fn a_parent_path_that_does_not_fit_ends_with_an_ellipsis_before_the_count() {
        let parent = "/very/long/".repeat(20);
        let shown = render_row(&format!("{parent}work"), 8, 60);
        assert!(shown.trim_end().ends_with("… 8 chats"), "{shown}");
        assert_eq!(crate::text::width(&shown), 60);
    }

    #[test]
    fn the_longest_parent_that_fits_uses_every_cell_before_the_count() {
        let shown = render_row("/abcdefghijkl/work", 8, 40);
        assert!(shown.contains("/abcdefghijkl/ "), "{shown}");
        assert!(!shown.contains('…'));
    }
}
