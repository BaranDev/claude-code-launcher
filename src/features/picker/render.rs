use crate::chats::{Chat, format_age, project_color};
use crate::color::Rgb;
use crate::features::details::details_lines;
use crate::search::{Query, parse_query, scope_line};
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Painter};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

use super::Picker;
use super::layout::{Layout, Mode, find_first_visible_row};

struct View<'a> {
    picker: &'a Picker,
    chats: &'a [Chat],
    colors: &'a Colors,
    skin: &'a Skin,
    painter: &'a Painter,
    query: Query,
    now_ms: i64,
}

impl View<'_> {
    fn fg(&self, color: Rgb) -> String {
        self.painter.fg(color)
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
        now_ms: read_now_ms(),
    };
    let mut screen = Screen::new(layout.w, layout.h);
    match layout.mode {
        Mode::TooSmall => draw_too_small(&mut screen, &view, layout),
        Mode::Plain => draw_plain(&mut screen, &view, layout),
        Mode::Framed => draw_framed(&mut screen, &view, layout, header),
    }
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
    screen.put_line(0, layout.footer.y, build_footer_line(view, layout.w));
}

fn draw_framed(screen: &mut Screen, view: &View, layout: &Layout, header: &[String]) {
    if let Some(rect) = layout.header {
        draw_header_box(screen, view, rect, header);
    }
    let (search_label, list_label) = match view.has_chats() {
        true => (" SEARCH ", " RECENT CHATS "),
        false => (" NEW CHAT ", " NO CHATS YET "),
    };
    draw_framed_box(
        screen,
        view,
        layout.search,
        view.colors.border_search,
        search_label,
    );
    let search = layout.search.inner();
    screen.put_line(search.x, search.y, build_search_line(view, search.w));
    draw_scope_line(screen, view, layout.scope, 4);
    draw_framed_box(
        screen,
        view,
        layout.list,
        view.colors.border_list,
        list_label,
    );
    draw_list_rows(screen, view, layout.list_area());
    if let Some(rect) = layout.details {
        draw_framed_box(screen, view, rect, view.colors.border_details, " DETAILS ");
        draw_details(screen, view, rect.inner());
    }
    draw_message(screen, view, layout);
    screen.put_line(0, layout.footer.y, build_footer_line(view, layout.w));
}

fn draw_framed_box(screen: &mut Screen, view: &View, rect: Rect, border: Rgb, label: &str) {
    let style = BoxStyle {
        border,
        label,
        label_color: view.colors.label,
    };
    screen.draw_box(view.painter, rect, &style);
}

fn draw_header_box(screen: &mut Screen, view: &View, rect: Rect, header: &[String]) {
    draw_framed_box(screen, view, rect, view.colors.border_search, "");
    let inner = rect.inner();
    let width = inner.w.saturating_sub(2);
    for (row, painted) in header.iter().take(inner.h).enumerate() {
        let mut line = Line::new(view.painter, width);
        line.push_painted(painted);
        screen.put_line(inner.x + 1, inner.y + row, line);
    }
}

fn pick_ghost_text(has_chats: bool) -> String {
    if has_chats {
        return "search chats, or type a folder for a new one".to_string();
    }
    let example = match cfg!(windows) {
        true => "D:\\code\\my-project",
        false => "~/code/my-project",
    };
    format!("type a folder path, like {example}")
}

struct QueryWindow {
    before: String,
    at_cursor: String,
    after: String,
}

fn find_query_window(query: &str, cursor: usize, cells: usize) -> QueryWindow {
    let glyphs: Vec<char> = query.chars().collect();
    let cursor = cursor.min(glyphs.len());
    let cursor_width = glyphs
        .get(cursor)
        .map_or(1, |glyph| text::char_width(*glyph).max(1));
    let mut start = cursor;
    let mut used = cursor_width;
    while start > 0 && used + text::char_width(glyphs[start - 1]) <= cells {
        start -= 1;
        used += text::char_width(glyphs[start]);
    }
    let mut end = (cursor + 1).min(glyphs.len());
    while end < glyphs.len() && used + text::char_width(glyphs[end]) <= cells {
        used += text::char_width(glyphs[end]);
        end += 1;
    }
    QueryWindow {
        before: glyphs[start..cursor].iter().collect(),
        at_cursor: glyphs
            .get(cursor)
            .map_or(" ".to_string(), |glyph| glyph.to_string()),
        after: glyphs[(cursor + 1).min(end)..end].iter().collect(),
    }
}

fn build_search_line<'a>(view: &View<'a>, width: usize) -> Line<'a> {
    let colors = view.colors;
    let mut line = Line::new(view.painter, width);
    let info = format!("{}/{}", view.picker.hits.len(), view.chats.len());
    let info_room = text::width(&info) + 2;
    let has_info = view.has_chats() && width >= info_room + 3 + 4;
    let area = match has_info {
        true => width - info_room,
        false => width,
    };
    line.push("", " ");
    line.push(&view.fg(colors.accent), "›");
    line.push("", " ");
    let window = find_query_window(
        &view.picker.query,
        view.picker.cursor,
        area.saturating_sub(line.count_used_cells()),
    );
    let query_style = format!("{}{BOLD}", view.fg(colors.text));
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
    if view.query.text.is_empty() {
        let ghost = pick_ghost_text(view.has_chats());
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

fn draw_scope_line(screen: &mut Screen, view: &View, rect: Rect, indent: usize) {
    if !view.has_chats() || rect.h == 0 {
        return;
    }
    let mut line = Line::new(view.painter, rect.w);
    line.pad_to(indent);
    line.push(&view.fg(view.colors.dim), scope_line(&view.query));
    screen.put_line(rect.x, rect.y, line);
}

fn pick_age_color(colors: &Colors, now_ms: i64, ts_ms: i64) -> Rgb {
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
        true => "▶",
        false => " ",
    };
    let bar = view.fg(pick_bar_color(colors, &chat.leaf));
    line.push("", " ");
    line.push(&view.fg(colors.pointer), pointer);
    line.push("", " ");
    line.push(&bar, "▌");
    line.push("", " ");
    let age = format_age(view.now_ms, chat.ts_ms);
    line.push(
        &view.fg(pick_age_color(colors, view.now_ms, chat.ts_ms)),
        &format!("{age:>4}"),
    );
    line.push("", "  ");
    let title_style = match is_selected {
        true => format!("{}{BOLD}", view.fg(colors.text)),
        false => view.fg(colors.text),
    };
    let has_leaf = line.count_free_cells() >= 12 + 2 + leaf_w;
    let title_w = match has_leaf {
        true => line.count_free_cells() - 2 - leaf_w,
        false => line.count_free_cells(),
    };
    line.push_within(&title_style, &chat.title, title_w);
    if has_leaf {
        line.pad_to(width - leaf_w);
        line.push(&bar, &chat.leaf);
    }
    line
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
        cell.push(&view.fg(view.colors.scrollbar), "┃");
    }
    cell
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
    for row in 0..area.h {
        let index = first + row;
        let found = picker
            .hits
            .get(index)
            .and_then(|hit| view.chats.get(hit.index));
        let line = match found {
            Some(chat) => build_chat_row(view, chat, index == picker.selected, row_w, leaf_w),
            None => Line::new(view.painter, row_w),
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
    line.push(&style, "✖ ");
    line.push(&style, message);
    screen.put_line(rect.x, rect.y, line);
}

struct Hint {
    key: &'static str,
    action: String,
    keep_rank: u8,
}

fn make_hint(key: &'static str, action: &str, keep_rank: u8) -> Hint {
    Hint {
        key,
        action: action.to_string(),
        keep_rank,
    }
}

fn list_hints(has_chats: bool, has_animations: bool) -> Vec<Hint> {
    let animations = match has_animations {
        true => "animations on",
        false => "animations off",
    };
    if !has_chats {
        return vec![
            make_hint("folder + enter", "start a chat there", 3),
            make_hint("ctrl-a", animations, 1),
            make_hint("F1", "status", 2),
            make_hint("esc", "shell", 4),
        ];
    }
    vec![
        make_hint("↑↓ wheel", "move", 1),
        make_hint("enter / double-click", "resume", 6),
        make_hint("type", "filter", 0),
        make_hint("folder + enter", "new chat", 3),
        make_hint("ctrl-a", animations, 2),
        make_hint("F1", "status", 4),
        make_hint("esc", "shell", 5),
    ]
}

fn measure_hints(hints: &[Hint]) -> usize {
    let words: usize = hints
        .iter()
        .map(|hint| text::width(hint.key) + 1 + text::width(&hint.action))
        .sum();
    words + 3 * hints.len().saturating_sub(1)
}

fn build_footer_line<'a>(view: &View<'a>, width: usize) -> Line<'a> {
    let mut hints = list_hints(view.has_chats(), view.picker.has_animations);
    while !hints.is_empty() && measure_hints(&hints) + 1 > width {
        let lowest = hints
            .iter()
            .enumerate()
            .min_by_key(|(_, hint)| hint.keep_rank)
            .map_or(0, |(index, _)| index);
        hints.remove(lowest);
    }
    let mut line = Line::new(view.painter, width);
    let key_style = view.fg(view.colors.accent);
    let action_style = view.fg(view.colors.dim);
    for (index, hint) in hints.iter().enumerate() {
        let gap = match index {
            0 => " ",
            _ => "   ",
        };
        line.push("", gap);
        line.push(&key_style, hint.key);
        line.push("", " ");
        line.push(&action_style, &hint.action);
    }
    line
}
