use std::collections::HashSet;

use crate::chats::retention::describe_days_left;
use crate::chats::{Chat, format_age};
use crate::organize::Group;
use crate::search::{Searcher, Via};
use crate::term::{BOLD, Mark};
use crate::text;
use crate::ui::{Line, Rect, Screen};

use super::folder_rows::{build_folder_line, format_chat_count};
use super::footer::count_slide_steps;
use super::layout::find_first_visible_row;
use super::manager_rows::draw_manager_rows;
use super::render::{View, pick_age_color, pick_bar_color};
use super::row_notes::{TitleRoom, share_title_room, slide_notes};
use super::rows::ListRow;

pub(super) struct RowFlags<'a> {
    pub depth: usize,
    pub is_favorite: bool,
    pub is_marked: bool,
    pub group: Option<&'a str>,
}

struct TitlePlan {
    title: String,
    star_len: usize,
    notes: String,
    has_leaf: bool,
    width: usize,
    room: TitleRoom,
}

pub(super) fn find_leaf_width(chats: &[Chat]) -> usize {
    chats
        .iter()
        .map(|chat| text::width(&chat.leaf))
        .max()
        .unwrap_or(0)
        .min(16)
}

pub(super) fn is_any_notice_sliding(view: &View, area: Rect) -> bool {
    if area.w == 0 || area.h == 0 || view.is_folder_view() {
        return false;
    }
    let picker = view.picker;
    let shown = picker.shown_count();
    let first = find_first_visible_row(picker.scroll, picker.selected, area.h, shown);
    let leaf_w = find_leaf_width(view.chats);
    (first..shown.min(first + area.h)).any(|index| {
        let Some(ListRow::Chat { hit, depth }) = picker.rows.get(index) else {
            return false;
        };
        let Some((_, chat, flags)) = find_chat_row(view, *hit, *depth) else {
            return false;
        };
        let free = start_chat_row(view, chat, false, area.w - 1, &flags).count_free_cells();
        plan_title(view, chat, &flags, free, leaf_w).room.is_sliding
    })
}

pub(super) fn draw_list_rows(screen: &mut Screen, view: &View, area: Rect) {
    if area.w == 0 || area.h == 0 {
        return;
    }
    let picker = view.picker;
    if picker.is_manager {
        return draw_manager_rows(screen, view, area);
    }
    let first =
        find_first_visible_row(picker.scroll, picker.selected, area.h, picker.shown_count());
    let leaf_w = find_leaf_width(view.chats);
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

pub(super) fn build_scrollbar_cell<'a>(
    view: &View<'a>,
    row: usize,
    first: usize,
    rows: usize,
) -> Line<'a> {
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
        Some(ListRow::TabSet { .. }) | None => Line::new(view.painter, row_w),
    }
}

pub(super) fn find_chat_row<'b>(
    view: &'b View,
    position: usize,
    depth: usize,
) -> Option<(Via, &'b Chat, RowFlags<'b>)> {
    let picker = view.picker;
    let hit = picker.hits.get(position)?;
    let chat = view.chats.get(hit.index)?;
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
    Some((hit.via, chat, flags))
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
    let Some((via, chat, flags)) = find_chat_row(view, position, depth) else {
        return Line::new(view.painter, width);
    };
    let letters = find_row_letters(letter_finder, via, chat, view);
    build_chat_row(view, chat, &letters, is_selected, width, leaf_w, &flags)
}

pub(super) fn find_row_letters(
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

fn start_chat_row<'a>(
    view: &View<'a>,
    chat: &Chat,
    is_selected: bool,
    width: usize,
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
    line.push(&view.fg(colors.pointer), &gutter);
    line.push("", " ");
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", " ");
    line.push("", &" ".repeat(flags.depth * 2));
    line.push(
        &view.fg(pick_bar_color(colors, &chat.leaf)),
        &view.painter.glyph(Mark::Bar),
    );
    line.push("", " ");
    let age = format_age(view.now_ms, chat.ts_ms);
    line.push(
        &view.fg(pick_age_color(colors, view.now_ms, chat.ts_ms)),
        &format!("{age:>4}"),
    );
    line.push("", "  ");
    line
}

fn plan_title(view: &View, chat: &Chat, flags: &RowFlags, free: usize, leaf_w: usize) -> TitlePlan {
    let star = match flags.is_favorite {
        true => format!("{} ", view.painter.glyph(Mark::Star)),
        false => String::new(),
    };
    let title = format!("{star}{}", chat.title);
    let notes: String = [
        view.picker.live_notes.get(&chat.id).cloned(),
        flags.group.map(str::to_string),
        chat.days_left.map(describe_days_left),
        chat.is_in_trash.then(|| "can be restored".to_string()),
    ]
    .into_iter()
    .flatten()
    .map(|note| format!("  {} {note}", view.painter.glyph(Mark::Separator)))
    .collect();
    let has_leaf = free >= 12 + 2 + leaf_w;
    let width = match has_leaf {
        true => free - 2 - leaf_w,
        false => free,
    };
    let room = share_title_room(width, text::width(&title), text::width(&notes));
    TitlePlan {
        title,
        star_len: star.chars().count(),
        notes,
        has_leaf,
        width,
        room,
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
    let mut line = start_chat_row(view, chat, is_selected, width, flags);
    let plan = plan_title(view, chat, flags, line.count_free_cells(), leaf_w);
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
    let title_count = chat.title.chars().count();
    let title_letters: Vec<usize> = letters
        .iter()
        .copied()
        .filter(|&letter| letter < title_count)
        .map(|letter| letter + plan.star_len)
        .collect();
    let leaf_letters: Vec<usize> = letters
        .iter()
        .filter_map(|&letter| letter.checked_sub(title_count + 1))
        .collect();
    let title_end = line.count_used_cells() + plan.width;
    line.push_marked(
        [&title_style, &mark_style],
        &plan.title,
        &title_letters,
        plan.room.name,
    );
    let notes = match plan.room.is_sliding {
        true => {
            let step = count_slide_steps(view.picker.opened_at.elapsed());
            slide_notes(&plan.notes, plan.room.notes, step)
        }
        false => plan.notes,
    };
    let notes_room = title_end.saturating_sub(line.count_used_cells());
    line.push_within(&view.fg(colors.dim), &notes, notes_room);
    if plan.has_leaf {
        line.pad_to(width - leaf_w);
        let free = line.count_free_cells();
        let bar = view.fg(pick_bar_color(colors, &chat.leaf));
        line.push_marked([&bar, &mark_style], &chat.leaf, &leaf_letters, free);
    }
    line
}

fn start_folder_line<'a>(
    view: &View<'a>,
    width: usize,
    (is_selected, is_open): (bool, bool),
    (margin, indent): (usize, usize),
) -> (Line<'a>, String) {
    let (colors, painter) = (view.colors, view.painter);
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
    line.push("", &" ".repeat(margin));
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", &" ".repeat(1 + indent));
    line.push(&view.fg(colors.accent), &arrow);
    line.push("", " ");
    line.push(&view.fg(colors.accent), &painter.glyph(Mark::Folder));
    line.push("", " ");
    (line, title_style)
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
    let (mut line, title_style) = start_folder_line(view, width, (is_selected, is_open), (1, 0));
    if group.is_favorite {
        line.push(&title_style, &format!("{} ", painter.glyph(Mark::Star)));
    }
    let member_times = list_member_times(group, view.chats);
    let newest_ms = member_times.iter().copied().max().unwrap_or(0);
    let count = format_chat_count(member_times.len());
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
    let (mut line, title_style) =
        start_folder_line(view, width, (is_selected, is_open), (2, depth * 2));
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

pub(super) fn list_member_times(group: &Group, chats: &[Chat]) -> Vec<i64> {
    let member_ids: HashSet<&str> = group.members.iter().map(String::as_str).collect();
    chats
        .iter()
        .filter(|chat| member_ids.contains(chat.id.as_str()))
        .map(|chat| chat.ts_ms)
        .collect()
}
