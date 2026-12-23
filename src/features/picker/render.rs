use crate::chats::{Chat, project_color};
use crate::color::Rgb;
use crate::features::details::details_lines;
use crate::search::{Query, parse_query, scope_line_with};
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

use super::Picker;
use super::complete::find_popup_area;
use super::folder_rows::{draw_folder_details, pick_ghost_text, pick_list_labels};
use super::footer::build_footer_line;
use super::layout::{Layout, Mode};
use super::manager_view::{draw_manager, draw_manager_keys};
use super::query_window::find_query_window;
use super::render_rows::{draw_list_rows, is_any_notice_sliding};
use super::tabs::draw_tabs;

pub(super) struct View<'a> {
    pub(super) picker: &'a Picker,
    pub(super) chats: &'a [Chat],
    pub(super) colors: &'a Colors,
    pub(super) skin: &'a Skin,
    pub(super) painter: &'a Painter,
    pub(super) query: Query,
    pub(super) popup: Option<Rect>,
    pub(super) now_ms: i64,
}

impl View<'_> {
    pub(super) fn fg(&self, color: Rgb) -> String {
        self.painter.fg(color)
    }

    pub(super) fn is_folder_view(&self) -> bool {
        self.picker.is_folder_view
    }

    fn has_chats(&self) -> bool {
        !self.chats.is_empty()
    }
}

fn read_now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

fn look_at<'a>(
    p: &'a Picker,
    chats: &'a [Chat],
    skin: &'a Skin,
    layout: &Layout,
    painter: &'a Painter,
) -> View<'a> {
    View {
        picker: p,
        chats,
        colors: &skin.colors,
        skin,
        painter,
        query: parse_query(&p.query),
        popup: p.suggestions.as_ref().and_then(|suggestions| {
            find_popup_area(suggestions, p.find_text_before(suggestions), layout)
        }),
        now_ms: read_now_ms(),
    }
}

pub(super) fn is_list_sliding(
    p: &Picker,
    chats: &[Chat],
    skin: &Skin,
    layout: &Layout,
    painter: &Painter,
) -> bool {
    let view = look_at(p, chats, skin, layout, painter);
    layout.mode != Mode::TooSmall
        && !p.is_manager
        && is_any_notice_sliding(&view, layout.list_area())
}

pub fn render_picker(
    p: &Picker,
    chats: &[Chat],
    skin: &Skin,
    header: &[String],
    layout: &Layout,
    painter: &Painter,
) -> Vec<String> {
    let view = look_at(p, chats, skin, layout, painter);
    let mut screen = Screen::new(layout.w, layout.h);
    match layout.mode {
        Mode::TooSmall => draw_too_small(&mut screen, &view, layout),
        Mode::Plain => draw_plain(&mut screen, &view, layout),
        Mode::Framed => draw_framed(&mut screen, &view, layout, header),
        Mode::Open => draw_manager(&mut screen, &view, layout, header),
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
    let (search_label, list_label) = pick_list_labels(
        view.is_folder_view(),
        view.picker.is_directory_view(),
        view.has_chats(),
        view.picker.is_selecting(),
    );
    let list_label = match view.picker.is_deleted_view {
        true => " DELETED CHATS ",
        false => list_label,
    };
    let search_label = view.picker.rename_label().unwrap_or(search_label);
    let search_box = BoxStyle {
        border: colors.border_search,
        label: search_label,
        label_color: colors.accent,
    };
    screen.draw_box(view.painter, layout.search, &search_box);
    let search = layout.search.inner();
    screen.put_line(search.x, search.y, build_search_line(view, search.w));
    draw_scope_line(screen, view, layout.scope, 4);
    let list_title = match view.popup {
        Some(_) => "",
        None => list_label,
    };
    let list_box = BoxStyle {
        border: colors.border_list,
        label: match layout.tabs {
            Some(_) => "",
            None => list_title,
        },
        label_color: colors.accent,
    };
    screen.draw_box(view.painter, layout.list, &list_box);
    if let Some(tabs) = layout.tabs {
        draw_tabs(screen, view, tabs, layout.list, list_title);
    }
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
    if view.picker.is_manager {
        return draw_manager_keys(screen, view, row);
    }
    screen.put_line(
        row.x,
        row.y,
        build_footer_line(
            view.picker,
            view.has_chats(),
            view.colors,
            view.painter,
            row.w,
        ),
    );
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
    let info = format!("{} / {}", view.picker.shown_count(), view.picker.rows.len());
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
        let ghost = match view.picker.is_deleted_view {
            true => "search deleted chats".to_string(),
            false => pick_ghost_text(view.has_chats(), view.is_folder_view()),
        };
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
    let Some(hit) = view.picker.find_selected_hit() else {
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

pub(super) fn draw_message(screen: &mut Screen, view: &View, layout: &Layout) {
    let (Some(rect), Some(message)) = (layout.message, &view.picker.message) else {
        return;
    };
    let style = format!("{}{BOLD}", view.fg(view.colors.accent));
    let mut line = Line::new(view.painter, rect.w);
    line.push("", " ");
    let mark = match view.picker.is_asking() {
        true => "? ".to_string(),
        false => format!("{} ", view.painter.glyph(Mark::Error)),
    };
    line.push(&style, &mark);
    line.push(&style, message);
    screen.put_line(rect.x, rect.y, line);
}
