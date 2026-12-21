use std::collections::HashSet;

use crate::chats::{Chat, format_age};
use crate::organize::Group;
use crate::search::{Searcher, Via};
use crate::term::{BOLD, Mark};
use crate::text;
use crate::ui::{Line, Rect, Screen};

use super::folder_rows::{build_folder_line, format_chat_count};
use super::layout::find_first_visible_row;
use super::render::{View, pick_age_color, pick_bar_color};
use super::rows::ListRow;

pub(super) struct RowFlags<'a> {
    pub depth: usize,
    pub is_favorite: bool,
    pub is_marked: bool,
    pub group: Option<&'a str>,
}

pub(super) fn draw_list_rows(screen: &mut Screen, view: &View, area: Rect) {
    if area.w == 0 || area.h == 0 {
        return;
    }
    let picker = view.picker;
    let first =
        find_first_visible_row(picker.scroll, picker.selected, area.h, picker.shown_count());
    let leaf_w = view
        .chats
        .iter()
        .map(|chat| text::width(&chat.leaf))
        .max()
        .unwrap_or(0)
        .min(16);
    let row_w = area.w - 1;
    let has_name_query = view.query.names && !view.is_folder_view() && !view.query.text.is_empty();
    let mut letter_finder = has_name_query.then(Searcher::new);
    for row in 0..area.h {
        let index = first + row;
        let line = match view.is_folder_view() {
            true => build_folder_line(picker, view.colors, view.painter, view.now_ms, index, row_w),
            false => build_list_line(view, &mut letter_finder, index, row_w, leaf_w),
        };
        screen.put_line(area.x, area.y + row, line);
        screen.put_line(
            area.x + row_w,
            area.y + row,
            build_scrollbar_cell(view, row, first, area.h),
        );
    }
}

fn build_scrollbar_cell<'a>(view: &View<'a>, row: usize, first: usize, rows: usize) -> Line<'a> {
    let mut cell = Line::new(view.painter, 1);
    let total = view.picker.shown_count();
    if total <= rows {
        return cell;
    }
    let bar_len = (rows * rows / total).max(1);
    let bar_top = first * (rows - bar_len) / (total - rows);
    if (bar_top..bar_top + bar_len).contains(&row) {
        cell.push(
            &view.fg(view.colors.scrollbar),
            &view.painter.glyph(Mark::Scrollbar),
        );
    }
    cell
}

fn build_list_line<'a>(
    view: &View<'a>,
    letter_finder: &mut Option<Searcher>,
    index: usize,
    row_w: usize,
    leaf_w: usize,
) -> Line<'a> {
    let picker = view.picker;
    let is_selected = index == picker.selected;
    let row = picker
        .rows
        .get(index)
        .filter(|_| index < picker.shown_count());
    match row {
        Some(ListRow::Chat { hit, depth }) => build_hit_line(
            view,
            letter_finder,
            *hit,
            *depth,
            is_selected,
            row_w,
            leaf_w,
        ),
        Some(ListRow::Group { group_id, is_open }) => {
            build_group_line(view, group_id, *is_open, is_selected, row_w)
        }
        Some(ListRow::Branch {
            label,
            depth,
            is_open,
            count,
            ..
        }) => build_branch_line(view, label, *depth, *is_open, *count, is_selected, row_w),
        None => Line::new(view.painter, row_w),
    }
}

fn build_hit_line<'a>(
    view: &View<'a>,
    letter_finder: &mut Option<Searcher>,
    position: usize,
    depth: usize,
    is_selected: bool,
    width: usize,
    leaf_w: usize,
) -> Line<'a> {
    let picker = view.picker;
    let found = picker
        .hits
        .get(position)
        .and_then(|hit| view.chats.get(hit.index).map(|chat| (hit.via, chat)));
    let Some((via, chat)) = found else {
        return Line::new(view.painter, width);
    };
    let letters = find_row_letters(letter_finder, via, chat, view);
    let group = match view.query.words.is_empty() || picker.is_directory_view() {
        true => None,
        false => picker
            .organization
            .group_of(&chat.id)
            .map(|group| group.name.as_str()),
    };
    let flags = RowFlags {
        depth,
        is_favorite: !picker.is_directory_view()
            && picker.organization.favorite_chats.contains(&chat.id),
        is_marked: picker.marked.contains(&chat.id),
        group,
    };
    build_chat_row(view, chat, &letters, is_selected, width, leaf_w, &flags)
}

fn find_row_letters(
    letter_finder: &mut Option<Searcher>,
    via: Via,
    chat: &Chat,
    view: &View,
) -> Vec<usize> {
    match (letter_finder, via) {
        (Some(searcher), Via::Name) => searcher.find_name_letters(chat, &view.query),
        _ => Vec::new(),
    }
}

fn build_chat_row<'a>(
    view: &View<'a>,
    chat: &Chat,
    letters: &[usize],
    is_selected: bool,
    width: usize,
    leaf_w: usize,
    flags: &RowFlags,
) -> Line<'a> {
    let colors = view.colors;
    let mut line = Line::new(view.painter, width);
    if is_selected {
        line = line.on_background(colors.highlight_bg);
    }
    let pointer = match is_selected {
        true => view.painter.glyph(Mark::Pointer),
        false => " ".to_string(),
    };
    let gutter = match flags.is_marked {
        true => view.painter.glyph(Mark::Marker),
        false => " ".to_string(),
    };
    let bar = view.fg(pick_bar_color(colors, &chat.leaf));
    line.push(&view.fg(colors.pointer), &gutter);
    line.push("", " ");
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", " ");
    line.push("", &" ".repeat(flags.depth * 2));
    line.push(&bar, &view.painter.glyph(Mark::Bar));
    line.push("", " ");
    let age = format_age(view.now_ms, chat.ts_ms);
    line.push(
        &view.fg(pick_age_color(colors, view.now_ms, chat.ts_ms)),
        &format!("{age:>4}"),
    );
    line.push("", "  ");
    let (title_style, mark_style) = match is_selected {
        true => (
            format!("{}{BOLD}", view.fg(colors.text)),
            format!("{}{BOLD}", view.fg(colors.pointer)),
        ),
        false => (
            view.fg(colors.text),
            format!("{}{BOLD}", view.fg(colors.accent)),
        ),
    };
    let star = match flags.is_favorite {
        true => format!("{} ", view.painter.glyph(Mark::Star)),
        false => String::new(),
    };
    let star_len = star.chars().count();
    let title_text = format!("{star}{}", chat.title);
    let title_count = chat.title.chars().count();
    let title_letters: Vec<usize> = letters
        .iter()
        .copied()
        .filter(|&letter| letter < title_count)
        .map(|letter| letter + star_len)
        .collect();
    let leaf_letters: Vec<usize> = letters
        .iter()
        .filter_map(|&letter| letter.checked_sub(title_count + 1))
        .collect();
    let has_leaf = line.count_free_cells() >= 12 + 2 + leaf_w;
    let title_w = match has_leaf {
        true => line.count_free_cells() - 2 - leaf_w,
        false => line.count_free_cells(),
    };
    let suffix = match flags.group {
        Some(name) => format!("  {} {name}", view.painter.glyph(Mark::Separator)),
        None => String::new(),
    };
    let title_start = line.count_used_cells();
    let title_room = title_w.saturating_sub(text::width(&suffix));
    line.push_marked(
        [&title_style, &mark_style],
        &title_text,
        &title_letters,
        title_room,
    );
    let suffix_room = (title_start + title_w).saturating_sub(line.count_used_cells());
    line.push_within(&view.fg(colors.dim), &suffix, suffix_room);
    if has_leaf {
        line.pad_to(width - leaf_w);
        let free = line.count_free_cells();
        line.push_marked([&bar, &mark_style], &chat.leaf, &leaf_letters, free);
    }
    line
}

fn build_group_line<'a>(
    view: &View<'a>,
    group_id: &str,
    is_open: bool,
    is_selected: bool,
    width: usize,
) -> Line<'a> {
    let colors = view.colors;
    let painter = view.painter;
    let Some(group) = view
        .picker
        .organization
        .groups
        .iter()
        .find(|group| group.id == group_id)
    else {
        return Line::new(painter, width);
    };
    let mut line = Line::new(painter, width);
    if is_selected {
        line = line.on_background(colors.highlight_bg);
    }
    let pointer = match is_selected {
        true => painter.glyph(Mark::Pointer),
        false => " ".to_string(),
    };
    let title_style = match is_selected {
        true => format!("{}{BOLD}", view.fg(colors.text)),
        false => view.fg(colors.text),
    };
    let arrow = match is_open {
        true => painter.glyph(Mark::Down),
        false => painter.glyph(Mark::Next),
    };
    line.push("", " ");
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", " ");
    line.push(&view.fg(colors.accent), &arrow);
    line.push("", " ");
    line.push(&view.fg(colors.accent), &painter.glyph(Mark::Folder));
    line.push("", " ");
    if group.is_favorite {
        line.push(&title_style, &format!("{} ", painter.glyph(Mark::Star)));
    }
    let newest_ms = find_newest_member_ms(group, view.chats);
    let count = format_chat_count(group.members.len());
    let age = format_age(view.now_ms, newest_ms);
    let tail_w = text::width(&format!("  {count}  {age}"));
    line.push_within(
        &title_style,
        &group.name,
        line.count_free_cells().saturating_sub(tail_w),
    );
    line.push_within(
        &view.fg(colors.dim),
        &format!("  {count}"),
        line.count_free_cells(),
    );
    line.push_within(
        &view.fg(pick_age_color(colors, view.now_ms, newest_ms)),
        &format!("  {age}"),
        line.count_free_cells(),
    );
    line
}

fn build_branch_line<'a>(
    view: &View<'a>,
    label: &str,
    depth: usize,
    is_open: bool,
    count: usize,
    is_selected: bool,
    width: usize,
) -> Line<'a> {
    let colors = view.colors;
    let painter = view.painter;
    let mut line = Line::new(painter, width);
    if is_selected {
        line = line.on_background(colors.highlight_bg);
    }
    let pointer = match is_selected {
        true => painter.glyph(Mark::Pointer),
        false => " ".to_string(),
    };
    let title_style = match is_selected {
        true => format!("{}{BOLD}", view.fg(colors.text)),
        false => view.fg(colors.text),
    };
    let arrow = match is_open {
        true => painter.glyph(Mark::Down),
        false => painter.glyph(Mark::Next),
    };
    line.push("", " ");
    line.push("", " ");
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", " ");
    line.push("", &" ".repeat(depth * 2));
    line.push(&view.fg(colors.accent), &arrow);
    line.push("", " ");
    line.push(&view.fg(colors.accent), &painter.glyph(Mark::Folder));
    line.push("", " ");
    let tail = format!("  {count}");
    let tail_w = text::width(&tail);
    line.push_within(
        &title_style,
        label,
        line.count_free_cells().saturating_sub(tail_w),
    );
    line.push_within(&view.fg(colors.dim), &tail, line.count_free_cells());
    line
}

fn find_newest_member_ms(group: &Group, chats: &[Chat]) -> i64 {
    let member_ids: HashSet<&str> = group.members.iter().map(String::as_str).collect();
    chats
        .iter()
        .filter(|chat| member_ids.contains(chat.id.as_str()))
        .map(|chat| chat.ts_ms)
        .max()
        .unwrap_or(0)
}
