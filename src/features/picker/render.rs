use crate::chats::{Chat, format_age, project_color};
use crate::color::Rgb;
use crate::features::details::details_lines;
use crate::search::{Query, Searcher, Via, parse_query, scope_line_with};
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

use super::Picker;
use super::complete::find_popup_area;
use super::folder_rows::{
    build_folder_line, draw_folder_details, pick_ghost_text, pick_list_labels,
};
use super::hints::{pick_create_hints, pick_hints, pick_rename_hints};
use super::layout::{Layout, Mode, find_first_visible_row};
use super::query_window::find_query_window;

struct View<'a> {
    picker: &'a Picker,
    chats: &'a [Chat],
    colors: &'a Colors,
    skin: &'a Skin,
    painter: &'a Painter,
    query: Query,
    popup: Option<Rect>,
    now_ms: i64,
}

impl View<'_> {
    fn fg(&self, color: Rgb) -> String {
        self.painter.fg(color)
    }

    fn is_folder_view(&self) -> bool {
        self.picker.is_folder_view
    }

    fn has_chats(&self) -> bool {
        !self.chats.is_empty()
    }
}

fn read_now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

pub fn render_picker(
    p: &Picker,
    chats: &[Chat],
    skin: &Skin,
    header: &[String],
    layout: &Layout,
    painter: &Painter,
) -> Vec<String> {
    let view = View {
        picker: p,
        chats,
        colors: &skin.colors,
        skin,
        painter,
        query: parse_query(&p.query),
        popup: p
            .suggestions
            .as_ref()
            .and_then(|suggestions| find_popup_area(suggestions, &p.query, layout)),
        now_ms: read_now_ms(),
    };
    let mut screen = Screen::new(layout.w, layout.h);
    match layout.mode {
        Mode::TooSmall => draw_too_small(&mut screen, &view, layout),
        Mode::Plain => draw_plain(&mut screen, &view, layout),
        Mode::Framed => draw_framed(&mut screen, &view, layout, header),
    }
    draw_suggestions(&mut screen, &view);
    screen.into_lines()
}

fn draw_too_small(screen: &mut Screen, view: &View, layout: &Layout) {
    let mut line = Line::new(view.painter, layout.w);
    line.push(&view.fg(view.colors.dim), "terminal too small");
    screen.put_line(0, 0, line);
}

fn draw_plain(screen: &mut Screen, view: &View, layout: &Layout) {
    screen.put_line(0, layout.search.y, build_search_line(view, layout.w));
    draw_scope_line(screen, view, layout.scope, 2);
    draw_list_rows(screen, view, layout.list_area());
    draw_message(screen, view, layout);
    draw_hints(screen, view, layout);
}

fn draw_framed(screen: &mut Screen, view: &View, layout: &Layout, header: &[String]) {
    let colors = view.colors;
    if let Some(rect) = layout.header {
        draw_header_box(screen, view, rect, header);
    }
    let (search_label, list_label) = pick_list_labels(view.is_folder_view(), view.has_chats());
    let search_label = match view.picker.is_renaming() {
        true => " RENAME ",
        false => search_label,
    };
    let search_box = BoxStyle {
        border: colors.border_search,
        label: search_label,
        label_color: colors.accent,
    };
    screen.draw_box(view.painter, layout.search, &search_box);
    let search = layout.search.inner();
    screen.put_line(search.x, search.y, build_search_line(view, search.w));
    draw_scope_line(screen, view, layout.scope, 4);
    let list_box = BoxStyle {
        border: colors.border_list,
        label: match view.popup {
            Some(_) => "",
            None => list_label,
        },
        label_color: colors.accent,
    };
    screen.draw_box(view.painter, layout.list, &list_box);
    draw_list_rows(screen, view, layout.list_area());
    if let Some(rect) = layout.details {
        let details_box = BoxStyle {
            border: colors.border_details,
            label: " DETAILS ",
            label_color: colors.label,
        };
        screen.draw_box(view.painter, rect, &details_box);
        draw_details(screen, view, rect.inner());
    }
    screen.draw_box(
        view.painter,
        layout.footer,
        &make_unlabeled_box(colors.border_footer),
    );
    draw_message(screen, view, layout);
    draw_hints(screen, view, layout);
}

fn make_unlabeled_box(border: Rgb) -> BoxStyle<'static> {
    BoxStyle {
        border,
        label: "",
        label_color: border,
    }
}

fn draw_hints(screen: &mut Screen, view: &View, layout: &Layout) {
    let row = layout.find_hints_row();
    screen.put_line(row.x, row.y, build_footer_line(view, row.w));
}

fn draw_header_box(screen: &mut Screen, view: &View, rect: Rect, header: &[String]) {
    screen.draw_box(
        view.painter,
        rect,
        &make_unlabeled_box(view.colors.border_search),
    );
    let inner = rect.inner();
    let width = inner.w.saturating_sub(2);
    for (row, painted) in header.iter().take(inner.h).enumerate() {
        let mut line = Line::new(view.painter, width);
        line.push_painted(painted);
        screen.put_line(inner.x + 1, inner.y + row, line);
    }
}

fn build_search_line<'a>(view: &View<'a>, width: usize) -> Line<'a> {
    let colors = view.colors;
    let mut line = Line::new(view.painter, width);
    let info = format!("{}/{}", view.picker.hits.len(), view.chats.len());
    let info_room = text::width(&info) + 2;
    let is_renaming = view.picker.is_renaming();
    let has_info =
        view.has_chats() && !view.is_folder_view() && !is_renaming && width >= info_room + 3 + 4;
    let area = match has_info {
        true => width - info_room,
        false => width,
    };
    line.push("", " ");
    line.push(&view.fg(colors.accent), &view.painter.glyph(Mark::Prompt));
    line.push("", " ");
    let (edited, cursor) = view.picker.edited_text();
    let window = find_query_window(edited, cursor, area.saturating_sub(line.count_used_cells()));
    let query_style = format!("{}{BOLD}", view.fg(colors.pointer));
    line.push_within(
        &query_style,
        &window.before,
        area.saturating_sub(line.count_used_cells()),
    );
    line.push_within(
        "\x1b[7m",
        &window.at_cursor,
        area.saturating_sub(line.count_used_cells()),
    );
    line.push_within(
        &query_style,
        &window.after,
        area.saturating_sub(line.count_used_cells()),
    );
    if view.query.text.is_empty() && !is_renaming {
        let ghost = pick_ghost_text(view.has_chats(), view.is_folder_view());
        line.push_within(
            &view.fg(colors.ghost),
            &ghost,
            area.saturating_sub(line.count_used_cells()),
        );
    }
    if has_info {
        line.pad_to(width - info_room + 1);
        line.push(&view.fg(colors.dim), &info);
    }
    line
}

fn draw_suggestions(screen: &mut Screen, view: &View) {
    let (Some(suggestions), Some(rect)) = (&view.picker.suggestions, view.popup) else {
        return;
    };
    let colors = view.colors;
    screen.clear_area(rect);
    screen.draw_box(
        view.painter,
        rect,
        &BoxStyle {
            border: colors.border_search,
            label: "",
            label_color: colors.border_search,
        },
    );
    let inner = rect.inner();
    let token_width = suggestions.token_width();
    for (row, scope) in suggestions.items.iter().enumerate() {
        let mut line = Line::new(view.painter, inner.w);
        if row == suggestions.selected {
            line = line.on_background(colors.highlight_bg);
        }
        line.push("", " ");
        line.push(
            &format!("{}{BOLD}", view.fg(colors.pointer)),
            &format!("{:<token_width$}", scope.token),
        );
        line.push("", "  ");
        line.push(&view.fg(colors.dim), scope.hint);
        screen.put_line(inner.x, inner.y + row, line);
    }
}

fn draw_scope_line(screen: &mut Screen, view: &View, rect: Rect, indent: usize) {
    if !view.has_chats() || rect.h == 0 || view.popup.is_some() {
        return;
    }
    let mut line = Line::new(view.painter, rect.w);
    line.pad_to(indent);
    line.push(
        &view.fg(view.colors.dim),
        &scope_line_with(&view.query, &view.painter.glyph(Mark::Separator)),
    );
    screen.put_line(rect.x, rect.y, line);
}

pub(super) fn pick_age_color(colors: &Colors, now_ms: i64, ts_ms: i64) -> Rgb {
    match (now_ms - ts_ms) / 1000 {
        ..3600 => colors.age[0],
        3600..86400 => colors.age[1],
        86400..604800 => colors.age[2],
        _ => colors.age[3],
    }
}

pub(super) fn pick_bar_color(colors: &Colors, leaf: &str) -> Rgb {
    if colors.project.is_empty() {
        return colors.text;
    }
    project_color(leaf, &colors.project)
}

fn build_chat_row<'a>(
    view: &View<'a>,
    chat: &Chat,
    letters: &[usize],
    is_selected: bool,
    width: usize,
    leaf_w: usize,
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
    let bar = view.fg(pick_bar_color(colors, &chat.leaf));
    line.push("", " ");
    line.push(&view.fg(colors.pointer), &pointer);
    line.push("", " ");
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
    let title_count = chat.title.chars().count();
    let title_letters: Vec<usize> = letters
        .iter()
        .copied()
        .filter(|&letter| letter < title_count)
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
    line.push_marked(
        [&title_style, &mark_style],
        &chat.title,
        &title_letters,
        title_w,
    );
    if has_leaf {
        line.pad_to(width - leaf_w);
        let free = line.count_free_cells();
        line.push_marked([&bar, &mark_style], &chat.leaf, &leaf_letters, free);
    }
    line
}

fn find_row_letters(
    letter_finder: &mut Option<Searcher>,
    via: Via,
    chat: &Chat,
    query: &Query,
) -> Vec<usize> {
    match (letter_finder, via) {
        (Some(searcher), Via::Name) => searcher.find_name_letters(chat, query),
        _ => Vec::new(),
    }
}

fn build_scrollbar_cell<'a>(view: &View<'a>, row: usize, first: usize, rows: usize) -> Line<'a> {
    let mut cell = Line::new(view.painter, 1);
    let total = view.picker.hits.len();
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
    let found = view
        .picker
        .hits
        .get(index)
        .and_then(|hit| view.chats.get(hit.index).map(|chat| (hit.via, chat)));
    let Some((via, chat)) = found else {
        return Line::new(view.painter, row_w);
    };
    let letters = find_row_letters(letter_finder, via, chat, &view.query);
    let is_selected = index == view.picker.selected;
    build_chat_row(view, chat, &letters, is_selected, row_w, leaf_w)
}

fn draw_list_rows(screen: &mut Screen, view: &View, area: Rect) {
    if area.w == 0 || area.h == 0 {
        return;
    }
    let picker = view.picker;
    let first = find_first_visible_row(picker.scroll, picker.selected, area.h, picker.hits.len());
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

fn draw_details(screen: &mut Screen, view: &View, area: Rect) {
    if view.is_folder_view() {
        return draw_folder_details(
            screen,
            view.picker,
            view.chats,
            view.skin,
            view.painter,
            view.now_ms,
            area,
        );
    }
    let Some(hit) = view.picker.hits.get(view.picker.selected) else {
        return;
    };
    let Some(chat) = view.chats.get(hit.index) else {
        return;
    };
    let lines = details_lines(
        chat,
        &hit.via,
        &view.query.words,
        area.w,
        view.skin,
        view.painter,
        view.now_ms,
    );
    for (row, line) in lines.into_iter().take(area.h).enumerate() {
        screen.put(area.x, area.y + row, area.w, line);
    }
}

fn draw_message(screen: &mut Screen, view: &View, layout: &Layout) {
    let (Some(rect), Some(message)) = (layout.message, &view.picker.message) else {
        return;
    };
    let style = format!("{}{BOLD}", view.fg(view.colors.accent));
    let mut line = Line::new(view.painter, rect.w);
    line.push("", " ");
    let mark = match (view.picker.is_confirming_create(), view.picker.is_notice) {
        (true, _) => "? ".to_string(),
        (false, true) => format!("{} ", view.painter.glyph(Mark::Success)),
        (false, false) => format!("{} ", view.painter.glyph(Mark::Error)),
    };
    line.push(&style, &mark);
    line.push(&style, message);
    screen.put_line(rect.x, rect.y, line);
}

fn build_footer_line<'a>(view: &View<'a>, width: usize) -> Line<'a> {
    let hints = match (
        view.picker.is_confirming_create(),
        view.picker.is_renaming(),
    ) {
        (true, _) => pick_create_hints(width),
        (false, true) => pick_rename_hints(width),
        (false, false) => pick_hints(
            view.is_folder_view(),
            view.has_chats(),
            view.picker.has_animations,
            width,
        ),
    };
    let mut line = Line::new(view.painter, width);
    let key_style = view.fg(view.colors.accent);
    let action_style = view.fg(view.colors.dim);
    for (index, hint) in hints.iter().enumerate() {
        let gap = match index {
            0 => " ",
            _ => "   ",
        };
        line.push("", gap);
        let key = hint
            .key
            .replace('↑', &view.painter.glyph(Mark::Up))
            .replace('↓', &view.painter.glyph(Mark::Down));
        line.push(&key_style, &key);
        line.push("", " ");
        line.push(&action_style, &hint.action);
    }
    line
}
