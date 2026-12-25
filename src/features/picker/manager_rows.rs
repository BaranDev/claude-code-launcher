use jiff::Zoned;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::chats::Chat;
use crate::chats::retention::describe_days_left;
use crate::color::Rgb;
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{Line, Rect, Screen};

use super::folder_rows::{format_chat_count, split_leaf};
use super::folders::starts_like_path;
use super::layout::find_first_visible_row;
use super::render::{View, pick_bar_color};
use super::render_rows::{
    RowFlags, build_scrollbar_cell, find_chat_row, find_leaf_width, find_row_letters,
    list_member_times,
};
use super::rows::ListRow;
use super::saved_tabs::describe_set_size;
use super::strip_scope_tokens;
use crate::search::Searcher;

const DAY_CELLS: usize = 11;

struct Status {
    words: String,
    color: Rgb,
}

struct Columns {
    first: usize,
    today: Date,
    has_days: bool,
    is_short: bool,
    status_w: usize,
    leaf_w: usize,
    width: usize,
}

pub(super) fn describe_day(ts_ms: i64, today: Date) -> String {
    let Ok(stamp) = jiff::Timestamp::from_millisecond(ts_ms) else {
        return String::new();
    };
    let day = stamp.to_zoned(TimeZone::system()).date();
    match (today - day).get_days() {
        ..=0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        2..=6 => "This week".to_string(),
        _ if day.year() == today.year() => day.strftime("%B").to_string(),
        _ => day.strftime("%b %Y").to_string(),
    }
}

pub(super) fn pick_dot(painter: &Painter) -> &'static str {
    match painter.is_unicode() {
        true => "●",
        false => "*",
    }
}

fn find_group<'b>(view: &'b View, group_id: &str) -> Option<&'b crate::organize::Group> {
    let groups = &view.picker.organization.groups;
    groups.iter().find(|group| group.id == group_id)
}

fn find_row_day(view: &View, today: Date, index: usize) -> Option<String> {
    if view.is_folder_view() {
        let hit = view.picker.hits.get(index)?;
        let used_ms = view.picker.folders.rows.get(hit.index)?.last_ms?;
        return Some(describe_day(used_ms, today));
    }
    let (is_favorite, ts_ms) = match view.picker.rows.get(index)? {
        ListRow::Chat { hit, depth } => {
            let (_, chat, flags) = find_chat_row(view, *hit, *depth)?;
            (flags.is_favorite, chat.ts_ms)
        }
        ListRow::Group { group_id, .. } => {
            let group = find_group(view, group_id)?;
            let newest = list_member_times(group, view.chats).into_iter().max();
            (group.is_favorite, newest?)
        }
        ListRow::TabSet { name } => {
            let set = view.picker.organization.find_tab_set(name)?;
            (false, set.saved_ms)
        }
        ListRow::Branch { .. } => return None,
    };
    Some(match is_favorite {
        true => "Favorites".to_string(),
        false => describe_day(ts_ms, today),
    })
}

fn name_day(view: &View, columns: &Columns, index: usize) -> String {
    let day = find_row_day(view, columns.today, index);
    let above = index
        .checked_sub(1)
        .filter(|above| *above >= columns.first)
        .and_then(|above| find_row_day(view, columns.today, above));
    match day == above {
        true => String::new(),
        false => day.unwrap_or_default(),
    }
}

fn describe_days(days: i64, is_short: bool) -> String {
    match (is_short, days) {
        (true, 0) => "last day".to_string(),
        (true, 1) => "1 day left".to_string(),
        (true, days) => format!("{days} days left"),
        (false, days) => describe_days_left(days)
            .trim_start_matches("Gets ")
            .to_string(),
    }
}

fn find_status(view: &View, chat: &Chat, flags: &RowFlags, is_short: bool) -> Option<Status> {
    let colors = view.colors;
    let dot = pick_dot(view.painter);
    if let Some(note) = view.picker.live_notes.get(&chat.id) {
        let (words, color) = match note.as_str() {
            "needs your answer" => (format!("{dot} needs you"), colors.accent),
            "working" => (format!("{dot} working"), colors.label),
            _ => (note.clone(), colors.dim),
        };
        return Some(Status { words, color });
    }
    if let Some(days) = chat.days_left {
        return Some(Status {
            words: describe_days(days, is_short),
            color: colors.age[1],
        });
    }
    let words = match (chat.is_in_trash, flags.group) {
        (true, _) => "can be restored".to_string(),
        (false, group) => group?.to_string(),
    };
    Some(Status {
        words,
        color: colors.dim,
    })
}

fn list_shown_statuses(
    view: &View,
    rows: std::ops::Range<usize>,
    is_short: bool,
) -> Vec<(usize, usize)> {
    rows.filter_map(|index| match view.picker.rows.get(index)? {
        ListRow::Chat { hit, depth } => find_chat_row(view, *hit, *depth),
        _ => None,
    })
    .filter_map(|(_, chat, flags)| {
        let status = find_status(view, chat, &flags, is_short)?;
        Some((text::width(&chat.title), text::width(&status.words) + 2))
    })
    .collect()
}

fn find_widest(cells: impl Iterator<Item = usize>) -> usize {
    cells.max().unwrap_or(0)
}

fn plan_columns(view: &View, first: usize, rows: usize, width: usize) -> Columns {
    let shown = first..(first + rows).min(view.picker.shown_count());
    let today = Zoned::now().date();
    let has_day = |index| find_row_day(view, today, index).is_some();
    let is_tree = view.picker.is_directory_view();
    let has_days = !is_tree && width >= 50 && shown.clone().any(has_day);
    let day_cells = if has_days { DAY_CELLS } else { 0 };
    let free = width.saturating_sub(4 + day_cells);
    let leaf = match is_tree {
        true => DAY_CELLS + 2,
        false => find_leaf_width(view.chats) + 3,
    };
    let full = list_shown_statuses(view, shown.clone(), false);
    let is_short = full
        .iter()
        .any(|(name_w, status_w)| name_w + status_w + leaf > free);
    let statuses = match is_short {
        true => list_shown_statuses(view, shown, true),
        false => full,
    };
    let status_w = find_widest(statuses.into_iter().map(|(_, status_w)| status_w));
    Columns {
        first,
        today,
        has_days,
        is_short,
        status_w,
        leaf_w: match free >= 18 + status_w + leaf {
            true => leaf,
            false => 0,
        },
        width,
    }
}

fn start_row<'a>(
    view: &View<'a>,
    columns: &Columns,
    index: usize,
    is_marked: bool,
    depth: usize,
) -> Line<'a> {
    let (colors, painter) = (view.colors, view.painter);
    let mut line = Line::new(painter, columns.width);
    let is_selected = index == view.picker.selected;
    if is_selected {
        line = line.on_background(colors.highlight_bg);
    }
    let marks = [(is_marked, Mark::Marker), (is_selected, Mark::Pointer)];
    for (is_shown, mark) in marks {
        let glyph = match is_shown {
            true => painter.glyph(mark),
            false => " ".to_string(),
        };
        line.push(&view.fg(colors.pointer), &glyph);
    }
    line.push("", " ");
    if columns.has_days {
        let day = name_day(view, columns, index);
        line.push(&view.fg(colors.dim), &day);
        line.pad_to(3 + DAY_CELLS);
    }
    line.push("", &"  ".repeat(depth));
    line
}

fn pick_name_style(view: &View, is_selected: bool) -> String {
    match is_selected {
        true => format!("{}{BOLD}", view.fg(view.colors.text)),
        false => view.fg(view.colors.text),
    }
}

fn build_chat_line<'a>(
    view: &View<'a>,
    columns: &Columns,
    letter_finder: &mut Option<Searcher>,
    (index, hit, depth): (usize, usize, usize),
) -> Line<'a> {
    let Some((via, chat, flags)) = find_chat_row(view, hit, depth) else {
        return Line::new(view.painter, columns.width);
    };
    let letters = find_row_letters(letter_finder, via, chat, view);
    let mut line = start_row(view, columns, index, flags.is_marked, depth);
    if depth > 0 {
        line.push("", "  ");
    }
    let name_style = pick_name_style(view, index == view.picker.selected);
    let found_style = format!("{}{BOLD}", view.fg(view.colors.accent));
    let name_letters = chat.title.chars().count();
    let status = find_status(view, chat, &flags, columns.is_short);
    let right = columns.width - columns.leaf_w;
    let words_w = status
        .as_ref()
        .map_or(0, |status| (text::width(&status.words) + 2).min(right / 2));
    let in_line = right.saturating_sub(columns.status_w);
    let fits_in_line = line.count_used_cells() + text::width(&chat.title) <= in_line;
    let name_end = match (words_w > 0, fits_in_line) {
        (true, true) => in_line,
        _ => right.saturating_sub(words_w),
    };
    let room = name_end.saturating_sub(line.count_used_cells());
    let in_name: Vec<usize> = letters
        .iter()
        .copied()
        .filter(|letter| *letter < name_letters)
        .collect();
    line.push_marked([&name_style, &found_style], &chat.title, &in_name, room);
    if let Some(status) = status {
        line.pad_to(name_end + 2);
        line.push_within(&view.fg(status.color), &status.words, words_w);
    }
    if columns.leaf_w > 0 {
        let (words, color) = match view.picker.is_directory_view() {
            true => (describe_day(chat.ts_ms, columns.today), view.colors.dim),
            false => (chat.leaf.clone(), pick_bar_color(view.colors, &chat.leaf)),
        };
        let leaf = text::clip(&words, columns.leaf_w - 3);
        line.pad_to(columns.width - text::width(&leaf) - 1);
        let in_leaf: Vec<usize> = letters
            .iter()
            .filter(|_| !view.picker.is_directory_view())
            .filter_map(|letter| letter.checked_sub(name_letters + 1))
            .collect();
        let leaf_style = view.fg(color);
        let free = line.count_free_cells();
        line.push_marked([&leaf_style, &found_style], &leaf, &in_leaf, free);
    }
    line
}

fn build_folded_line<'a>(
    view: &View<'a>,
    columns: &Columns,
    (index, depth): (usize, usize),
    is_open: bool,
    (name, count): (&str, usize),
) -> Line<'a> {
    let arrow = match (is_open, view.painter.is_unicode()) {
        (true, true) => "▾".to_string(),
        (true, false) => view.painter.glyph(Mark::Down),
        (false, _) => view.painter.glyph(Mark::Next),
    };
    let mut line = start_row(view, columns, index, false, depth);
    line.push(&view.fg(view.colors.accent), &format!("{arrow} "));
    let count = format!("   {}", format_chat_count(count));
    let room = line.count_free_cells().saturating_sub(text::width(&count));
    let style = pick_name_style(view, index == view.picker.selected);
    line.push_within(&style, name, room);
    line.push(&view.fg(view.colors.dim), &count);
    line
}

fn build_set_line<'a>(view: &View<'a>, columns: &Columns, index: usize, name: &str) -> Line<'a> {
    let mut line = start_row(view, columns, index, false, 0);
    let set = view.picker.organization.find_tab_set(name);
    let count = format!("   {}", set.map(describe_set_size).unwrap_or_default());
    let room = line.count_free_cells().saturating_sub(text::width(&count));
    let style = pick_name_style(view, index == view.picker.selected);
    line.push_within(&style, name, room);
    line.push(&view.fg(view.colors.dim), &count);
    line
}

fn build_folder_line<'a>(view: &View<'a>, columns: &Columns, index: usize) -> Line<'a> {
    let (colors, picker) = (view.colors, view.picker);
    let hit = picker.hits.get(index);
    let Some(folder) = hit.and_then(|hit| picker.folders.rows.get(hit.index)) else {
        return Line::new(view.painter, columns.width);
    };
    let mut line = start_row(view, columns, index, false, 0);
    let (parent, leaf) = split_leaf(&folder.dir);
    let count = format_chat_count(folder.chats);
    let right = columns.width - text::width(&count) - 3;
    let room = |line: &Line| right.saturating_sub(line.count_used_cells());
    let name_style = pick_name_style(view, index == picker.selected);
    line.push_within(&name_style, leaf, room(&line));
    let typed = strip_scope_tokens(&picker.query);
    if !starts_like_path(&typed) {
        line.push_within(&view.fg(colors.dim), &format!("  {parent}"), room(&line));
    }
    line.pad_to(right + 2);
    line.push(&view.fg(colors.dim), &count);
    line
}

fn build_line<'a>(
    view: &View<'a>,
    columns: &Columns,
    letter_finder: &mut Option<Searcher>,
    index: usize,
) -> Line<'a> {
    if index >= view.picker.shown_count() {
        return Line::new(view.painter, columns.width);
    }
    if view.is_folder_view() {
        return build_folder_line(view, columns, index);
    }
    match view.picker.rows.get(index) {
        Some(ListRow::Chat { hit, depth }) => {
            build_chat_line(view, columns, letter_finder, (index, *hit, *depth))
        }
        Some(ListRow::Group { group_id, is_open }) => {
            let group = find_group(view, group_id);
            let name = group.map_or("", |group| group.name.as_str());
            let count = group.map_or(0, |group| list_member_times(group, view.chats).len());
            build_folded_line(view, columns, (index, 0), *is_open, (name, count))
        }
        Some(ListRow::Branch {
            label,
            depth,
            is_open,
            count,
            ..
        }) => build_folded_line(view, columns, (index, *depth), *is_open, (label, *count)),
        Some(ListRow::TabSet { name }) => build_set_line(view, columns, index, name),
        None => Line::new(view.painter, columns.width),
    }
}

pub(super) fn draw_manager_rows(screen: &mut Screen, view: &View, area: Rect) {
    let picker = view.picker;
    let first =
        find_first_visible_row(picker.scroll, picker.selected, area.h, picker.shown_count());
    let columns = plan_columns(view, first, area.h, area.w - 1);
    let has_name_query = view.query.names && !view.query.text.is_empty();
    let mut letter_finder = has_name_query.then(Searcher::new);
    for row in 0..area.h {
        let line = build_line(view, &columns, &mut letter_finder, first + row);
        screen.put_line(area.x, area.y + row, line);
        let scrollbar = build_scrollbar_cell(view, row, first, area.h);
        screen.put_line(area.x + area.w - 1, area.y + row, scrollbar);
    }
}
