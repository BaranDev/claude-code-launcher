use std::borrow::Cow;

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::chats::{Chat, format_age, project_color};
use crate::color::{Rgb, ramp};
use crate::features::details::details_lines;
use crate::features::intro::greeting;
use crate::scene::{Frame, ImageSet, Scene, logo_cells};
use crate::search::{Query, parse_query, scope_line};
use crate::skin::{Colors, Skin, Tint};
use crate::term::{BOLD, Painter, RESET};
use crate::text;

use super::Picker;
use super::layout::{Layout, Mode, Rect, find_first_visible_row};

fn remove_control_chars(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|glyph| if glyph.is_control() { ' ' } else { glyph })
            .collect(),
    )
}

fn shrink_to_cells(mut fitted: String, cells: usize) -> String {
    while text::width(&fitted) > cells {
        fitted.pop();
    }
    fitted
}

fn fit_text(painter: &Painter, text: &str, cells: usize) -> String {
    let safe = remove_control_chars(text);
    let plain = painter.plain(&safe);
    if text::width(&plain) <= cells {
        return plain.into_owned();
    }
    if cells < 3 {
        return shrink_to_cells(text::take_cells(&plain, cells), cells);
    }
    if painter.is_unicode() {
        return shrink_to_cells(text::clip(&plain, cells), cells);
    }
    let kept = shrink_to_cells(text::take_cells(&plain, cells - 3), cells - 3);
    format!("{kept}...")
}

fn clip_painted(painted: &str, cells: usize) -> (String, usize) {
    let mut clipped = String::with_capacity(painted.len());
    let mut used = 0;
    let mut glyphs = painted.chars();
    while let Some(glyph) = glyphs.next() {
        if glyph == '\x1b' {
            clipped.push(glyph);
            for code in glyphs.by_ref() {
                clipped.push(code);
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        let glyph_width = text::char_width(glyph);
        if used + glyph_width > cells {
            break;
        }
        used += glyph_width;
        clipped.push(glyph);
    }
    clipped.push_str(RESET);
    (clipped, used)
}

pub(crate) struct Line<'a> {
    painter: &'a Painter,
    out: String,
    used: usize,
    width: usize,
    base: String,
}

impl<'a> Line<'a> {
    pub(crate) fn new(painter: &'a Painter, width: usize) -> Line<'a> {
        Line {
            painter,
            out: String::new(),
            used: 0,
            width,
            base: String::new(),
        }
    }

    fn on_background(mut self, color: Rgb) -> Line<'a> {
        self.base = self.painter.bg(color);
        self
    }

    fn room(&self) -> usize {
        self.width.saturating_sub(self.used)
    }

    pub(crate) fn push(&mut self, style: &str, text: &str) {
        self.push_within(style, text, self.room());
    }

    fn push_within(&mut self, style: &str, text: &str, cells: usize) {
        let fitted = fit_text(self.painter, text, cells.min(self.room()));
        if fitted.is_empty() {
            return;
        }
        self.used += text::width(&fitted);
        self.out.push_str(&self.base);
        self.out.push_str(style);
        self.out.push_str(&fitted);
        self.out.push_str(RESET);
    }

    pub(crate) fn push_gradient(&mut self, style: &str, text: &str, stops: &[Rgb]) {
        self.push_gradient_within(style, text, stops, self.room());
    }

    pub(crate) fn push_gradient_within(
        &mut self,
        style: &str,
        text: &str,
        stops: &[Rgb],
        cells: usize,
    ) {
        let fitted = fit_text(self.painter, text, cells.min(self.room()));
        if fitted.is_empty() {
            return;
        }
        let last = fitted.chars().count().saturating_sub(1).max(1) as f32;
        self.used += text::width(&fitted);
        self.out.push_str(&self.base);
        self.out.push_str(style);
        for (index, glyph) in fitted.chars().enumerate() {
            self.out
                .push_str(&self.painter.fg(ramp(stops, index as f32 / last)));
            self.out.push(glyph);
        }
        self.out.push_str(RESET);
    }

    fn push_painted(&mut self, painted: &str) {
        let (clipped, used) = clip_painted(painted, self.room());
        self.used += used;
        self.out.push_str(&clipped);
    }

    fn pad_to(&mut self, column: usize) {
        let spaces = column.min(self.width).saturating_sub(self.used);
        if spaces == 0 {
            return;
        }
        self.used += spaces;
        self.out.push_str(&self.base);
        self.out.push_str(&" ".repeat(spaces));
        self.out.push_str(RESET);
    }

    pub(crate) fn finish(mut self) -> String {
        self.pad_to(self.width);
        self.out
    }
}

struct Piece {
    x: usize,
    width: usize,
    text: String,
}

struct Screen {
    w: usize,
    rows: Vec<Vec<Piece>>,
}

impl Screen {
    fn new(w: usize, h: usize) -> Screen {
        Screen {
            w,
            rows: (0..h).map(|_| Vec::new()).collect(),
        }
    }

    fn put(&mut self, x: usize, y: usize, width: usize, text: String) {
        let Some(row) = self.rows.get_mut(y) else {
            return;
        };
        row.push(Piece { x, width, text });
    }

    fn put_line(&mut self, x: usize, y: usize, line: Line) {
        let width = line.width;
        self.put(x, y, width, line.finish());
    }

    fn into_lines(self) -> Vec<String> {
        let w = self.w;
        self.rows
            .into_iter()
            .map(|pieces| join_pieces(pieces, w))
            .collect()
    }
}

fn join_pieces(mut pieces: Vec<Piece>, w: usize) -> String {
    pieces.sort_by_key(|piece| piece.x);
    let mut line = String::new();
    let mut column = 0;
    for piece in pieces {
        if piece.x < column || piece.x + piece.width > w {
            continue;
        }
        line.push_str(&" ".repeat(piece.x - column));
        line.push_str(&piece.text);
        column = piece.x + piece.width;
    }
    line.push_str(&" ".repeat(w - column));
    line
}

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
    draw_frame(
        screen,
        view,
        layout.search,
        view.colors.border_search,
        search_label,
    );
    let search = layout.search.inner();
    screen.put_line(search.x, search.y, build_search_line(view, search.w));
    draw_scope_line(screen, view, layout.scope, 4);
    draw_frame(
        screen,
        view,
        layout.list,
        view.colors.border_list,
        list_label,
    );
    draw_list_rows(screen, view, layout.list_area());
    if let Some(rect) = layout.details {
        draw_frame(screen, view, rect, view.colors.border_details, " DETAILS ");
        draw_details(screen, view, rect.inner());
    }
    draw_message(screen, view, layout);
    screen.put_line(0, layout.footer.y, build_footer_line(view, layout.w));
}

struct BorderGlyphs {
    top_left: &'static str,
    top_right: &'static str,
    bottom_left: &'static str,
    bottom_right: &'static str,
    horizontal: &'static str,
    vertical: &'static str,
}

fn pick_border_glyphs(painter: &Painter) -> BorderGlyphs {
    if !painter.is_unicode() {
        return BorderGlyphs {
            top_left: "+",
            top_right: "+",
            bottom_left: "+",
            bottom_right: "+",
            horizontal: "-",
            vertical: "|",
        };
    }
    BorderGlyphs {
        top_left: "╭",
        top_right: "╮",
        bottom_left: "╰",
        bottom_right: "╯",
        horizontal: "─",
        vertical: "│",
    }
}

fn draw_frame(screen: &mut Screen, view: &View, rect: Rect, color: Rgb, label: &str) {
    if rect.w < 2 || rect.h < 2 {
        return;
    }
    let glyphs = pick_border_glyphs(view.painter);
    let border = view.fg(color);
    let inner = rect.w - 2;
    let label = match text::width(label) <= inner {
        true => label,
        false => "",
    };
    let before = (inner - text::width(label)) / 2;
    let after = inner - text::width(label) - before;
    let mut top = Line::new(view.painter, rect.w);
    top.push(&border, glyphs.top_left);
    top.push(&border, &glyphs.horizontal.repeat(before));
    top.push(&format!("{}{BOLD}", view.fg(view.colors.label)), label);
    top.push(&border, &glyphs.horizontal.repeat(after));
    top.push(&border, glyphs.top_right);
    screen.put_line(rect.x, rect.y, top);
    for row in rect.y + 1..rect.bottom() - 1 {
        for column in [rect.x, rect.x + rect.w - 1] {
            let mut side = Line::new(view.painter, 1);
            side.push(&border, glyphs.vertical);
            screen.put_line(column, row, side);
        }
    }
    let mut bottom = Line::new(view.painter, rect.w);
    bottom.push(&border, glyphs.bottom_left);
    bottom.push(&border, &glyphs.horizontal.repeat(inner));
    bottom.push(&border, glyphs.bottom_right);
    screen.put_line(rect.x, rect.bottom() - 1, bottom);
}

fn draw_header_box(screen: &mut Screen, view: &View, rect: Rect, header: &[String]) {
    draw_frame(screen, view, rect, view.colors.border_search, "");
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
        area.saturating_sub(line.used),
    );
    let query_style = format!("{}{BOLD}", view.fg(colors.text));
    line.push_within(&query_style, &window.before, area.saturating_sub(line.used));
    line.push_within("\x1b[7m", &window.at_cursor, area.saturating_sub(line.used));
    line.push_within(&query_style, &window.after, area.saturating_sub(line.used));
    if view.query.text.is_empty() {
        let ghost = pick_ghost_text(view.has_chats());
        line.push_within(
            &view.fg(colors.ghost),
            &ghost,
            area.saturating_sub(line.used),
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

fn pick_bar_color(colors: &Colors, leaf: &str) -> Rgb {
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
    let has_leaf = line.room() >= 12 + 2 + leaf_w;
    let title_w = match has_leaf {
        true => line.room() - 2 - leaf_w,
        false => line.room(),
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

fn find_most_active(chats: &[Chat]) -> Option<&str> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for chat in chats {
        match counts.iter_mut().find(|(leaf, _)| *leaf == chat.leaf) {
            Some(entry) => entry.1 += 1,
            None => counts.push((&chat.leaf, 1)),
        }
    }
    counts
        .iter()
        .rev()
        .max_by_key(|(_, count)| *count)
        .map(|(leaf, _)| *leaf)
}

fn count_today(chats: &[Chat], today: Date) -> usize {
    let zone = TimeZone::system();
    chats
        .iter()
        .filter_map(|chat| jiff::Timestamp::from_millisecond(chat.ts_ms).ok())
        .filter(|stamp| stamp.to_zoned(zone.clone()).date() == today)
        .count()
}

fn space_title_letters(title: &str) -> String {
    let letters: Vec<String> = title.chars().map(String::from).collect();
    letters.join(" ")
}

fn describe_stats(chats: &[Chat], today: Date) -> (String, Option<&str>) {
    let Some(top) = find_most_active(chats) else {
        let empty = "no chats yet  ·  type a folder below to start your first one";
        return (empty.to_string(), None);
    };
    let counts = format!(
        "{} chats  ·  {} today  ·  most active: ",
        chats.len(),
        count_today(chats, today)
    );
    (counts, Some(top))
}

struct Brand {
    logo: Vec<String>,
    logo_w: usize,
    text: String,
}

impl Brand {
    fn width(&self) -> usize {
        let gap = match self.logo.is_empty() {
            true => 0,
            false => 2,
        };
        self.logo_w + gap + text::width(&self.text)
    }

    fn first_logo_row(&self) -> usize {
        8usize.saturating_sub(self.logo.len()).min(2)
    }

    fn text_row(&self) -> usize {
        match self.logo.is_empty() {
            true => 4,
            false => self.first_logo_row() + self.logo.len().min(8) / 2,
        }
    }
}

fn build_brand(skin: &Skin, images: &ImageSet, painter: &Painter) -> Brand {
    let tint: &[Rgb] = match skin.logo.tint {
        Tint::Neon => &skin.colors.neon,
        Tint::None => &[],
    };
    let logo = images
        .logo
        .as_ref()
        .map(|sprite| logo_cells(sprite, tint, skin.colors.background, painter))
        .unwrap_or_default();
    let logo_w = match logo.is_empty() {
        true => 0,
        false => images.logo.as_ref().map_or(0, |sprite| sprite.w),
    };
    Brand {
        logo,
        logo_w,
        text: skin.text.brand.clone(),
    }
}

fn draw_brand_row(line: &mut Line, brand: &Brand, row: usize, skin: &Skin) {
    let logo_row = row.checked_sub(brand.first_logo_row());
    let cells = logo_row.and_then(|index| brand.logo.get(index));
    let start = line.used;
    if let Some(cells) = cells {
        line.push_painted(cells);
    }
    line.pad_to(start + brand.logo_w);
    if row != brand.text_row() {
        return;
    }
    if !brand.logo.is_empty() {
        line.push("", "  ");
    }
    line.push_gradient(BOLD, &brand.text, &skin.colors.neon);
}

fn push_stats(line: &mut Line, colors: &Colors, stats: &str, top: Option<&str>) {
    line.push(&line.painter.fg(colors.dim), stats);
    let Some(top) = top else {
        return;
    };
    line.push(&line.painter.fg(pick_bar_color(colors, top)), top);
}

fn render_thumbnail(skin: &Skin, images: &ImageSet, painter: &Painter) -> Vec<String> {
    let hidden_title = Frame {
        title_alpha: vec![0.0; skin.text.title.chars().count().max(1)],
        ..Frame::at(2.0)
    };
    Scene::new(skin, 34, 8)
        .render(skin, images, &hidden_title)
        .to_lines(painter)
}

#[allow(clippy::too_many_arguments)]
pub fn header_lines(
    chats: &[Chat],
    skin: &Skin,
    images: &ImageSet,
    painter: &Painter,
    width: usize,
    name: &str,
    hour: u8,
    today: Date,
) -> Vec<String> {
    let colors = &skin.colors;
    let title = space_title_letters(&skin.text.title);
    let greet = greeting(&skin.text, name, hour);
    let (stats, top) = describe_stats(chats, today);
    let stats_w = text::width(&stats) + top.map_or(0, text::width);
    let text_w = [text::width(&title), text::width(&greet), stats_w]
        .into_iter()
        .max()
        .unwrap_or(0);
    let has_art = width >= 34 + 3 + 12;
    let text_x = match has_art {
        true => 37,
        false => 0,
    };
    let art = match has_art {
        true => render_thumbnail(skin, images, painter),
        false => Vec::new(),
    };
    let brand = build_brand(skin, images, painter);
    let has_brand = has_art && width >= text_x + text_w + 2 + brand.width();
    let brand_x = width.saturating_sub(brand.width());
    (0..8)
        .map(|row| {
            let mut line = Line::new(painter, width);
            if let Some(cells) = art.get(row) {
                line.push_painted(cells);
                line.pad_to(text_x);
            }
            match row {
                2 => line.push_gradient(BOLD, &title, &colors.neon),
                4 => line.push(&painter.fg(colors.text), &greet),
                5 => push_stats(&mut line, colors, &stats, top),
                _ => {}
            }
            if has_brand {
                line.pad_to(brand_x);
                draw_brand_row(&mut line, &brand, row, skin);
            }
            line.finish()
        })
        .collect()
}
