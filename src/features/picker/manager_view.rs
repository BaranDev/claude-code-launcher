use crate::features::panel::push_keys;
use crate::search::scope_line_with;
use crate::term::{BOLD, Mark};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

use super::actions_list::bar_items;
use super::complete::Suggestions;
use super::folder_rows::pick_ghost_text;
use super::folders::looks_like_path;
use super::layout::Layout;
use super::manager_details::{draw_manager_details, draw_manager_folder, draw_manager_set};
use super::query_window::find_query_window;
use super::render::{View, draw_message};
use super::render_rows::draw_list_rows;
use super::{FOLDER_TOKEN, NAME_TOKEN, Picker};
use crate::features::actions::{ActionItem, describe_bar};

impl Picker {
    pub(super) fn count_hidden_letters(&self) -> usize {
        [NAME_TOKEN, FOLDER_TOKEN]
            .into_iter()
            .find(|token| self.is_manager && self.query.starts_with(token))
            .map_or(0, |token| token.chars().count())
    }

    pub(super) fn find_text_before(&self, suggestions: &Suggestions) -> &str {
        let hidden = self.count_hidden_letters().min(suggestions.start);
        &self.query[hidden..suggestions.start]
    }

    fn visible_text(&self) -> (&str, usize) {
        let (edited, cursor) = self.edited_text();
        if self.is_renaming() {
            return (edited, cursor);
        }
        let hidden = self.count_hidden_letters();
        (&edited[hidden..], cursor.saturating_sub(hidden))
    }
}

fn relabel(item: ActionItem, has_typed: bool) -> Option<ActionItem> {
    let label = match (item.key.as_str(), item.label.as_str()) {
        ("ctrl+f" | "ctrl+g" | "ctrl+d" | "ctrl+n", _) => return None,
        (_, "shell") if has_typed => "clear",
        (_, "shell") => "quit",
        ("enter", "open") => "show chats",
        ("enter", "close") => "hide chats",
        (_, "resume") => "open",
        (_, "chat tools") => "chat menu",
        (_, "tools") => "more",
        _ => return Some(item),
    };
    Some(ActionItem {
        label: label.to_string(),
        ..item
    })
}

fn list_footer_keys(picker: &Picker, has_chats: bool) -> String {
    let items = bar_items(picker, has_chats);
    let is_question = picker.is_selecting() || picker.is_asking() || picker.is_renaming();
    if is_question {
        return describe_bar(&items);
    }
    let has_typed = picker.has_typed_words();
    let items = items.into_iter();
    let shown: Vec<_> = items.filter_map(|item| relabel(item, has_typed)).collect();
    describe_bar(&shown)
}

fn pick_rule(view: &View) -> (&'static str, &'static str) {
    match view.painter.is_unicode() {
        true => ("─", "│"),
        false => ("-", "|"),
    }
}

fn put_rule(screen: &mut Screen, view: &View, x: usize, y: usize, width: usize) {
    let mut line = Line::new(view.painter, width);
    let rule = pick_rule(view).0.repeat(width);
    line.push(&view.fg(view.colors.border_footer), &rule);
    screen.put_line(x, y, line);
}

pub(super) fn draw_manager_keys(screen: &mut Screen, view: &View, row: Rect) {
    let mut line = Line::new(view.painter, row.w);
    let keys = list_footer_keys(view.picker, !view.chats.is_empty());
    push_keys(&mut line, view.painter, view.colors, &keys);
    let credit = "barandev";
    if line.count_free_cells() > credit.len() + 3 {
        line.pad_to(row.w - credit.len());
        line.push(&view.fg(view.colors.ghost), credit);
    }
    screen.put_line(row.x, row.y, line);
}

fn pick_ghost(view: &View, room: usize) -> String {
    match (view.picker.is_deleted_view, view.is_folder_view()) {
        (true, _) => "Search deleted chats".to_string(),
        (false, true) => "Pick a folder below, or type a path".to_string(),
        (false, false) if view.chats.is_empty() => pick_ghost_text(false, false),
        (false, false) if view.picker.is_saved_view() => "Search your saved tabs".to_string(),
        (false, false) => [
            "Search your chats, or type a folder to start a new one",
            "Search your chats, or type a folder",
        ]
        .into_iter()
        .find(|ghost| ghost.len() <= room)
        .unwrap_or("Search your chats")
        .to_string(),
    }
}

fn describe_side(view: &View, typed: &str) -> (&'static str, String) {
    let picker = view.picker;
    if picker.is_renaming() || view.chats.is_empty() || picker.is_deleted_view {
        return ("", String::new());
    }
    match (view.is_folder_view(), typed.is_empty()) {
        (true, _) => ("", String::new()),
        (false, true) => ("ctrl+n new chat", String::new()),
        (false, false) => ("", format!("{} found", picker.shown_count())),
    }
}

fn draw_search(screen: &mut Screen, view: &View, rect: Rect) {
    let colors = view.colors;
    let style = BoxStyle {
        border: colors.border_footer,
        label: view.picker.rename_label().unwrap_or_default(),
        label_color: colors.accent,
    };
    screen.draw_box(view.painter, rect, &style);
    let area = rect.inner();
    let (typed, cursor) = view.picker.visible_text();
    let (keys, found) = describe_side(view, typed);
    let side_w = match (keys.is_empty(), found.is_empty()) {
        (false, _) => text::width(keys) + 4,
        (true, false) => text::width(&found) + 2,
        (true, true) => 0,
    };
    let room = match area.w > side_w + 24 {
        true => area.w - side_w,
        false => area.w,
    };
    let mut line = Line::new(view.painter, area.w);
    line.push("", " ");
    line.push(&view.fg(colors.accent), &view.painter.glyph(Mark::Prompt));
    line.push("", " ");
    let window = find_query_window(typed, cursor, room.saturating_sub(line.count_used_cells()));
    let typed_style = format!("{}{BOLD}", view.fg(colors.text));
    let ghost = match typed.is_empty() && !view.picker.is_renaming() {
        true => pick_ghost(view, room.saturating_sub(line.count_used_cells() + 2)),
        false => String::new(),
    };
    for (style, part) in [
        (typed_style.as_str(), &window.before),
        ("\x1b[7m", &window.at_cursor),
        (typed_style.as_str(), &window.after),
        (&view.fg(colors.ghost), &ghost),
    ] {
        let free = room.saturating_sub(line.count_used_cells());
        line.push_within(style, part, free);
    }
    if room < area.w {
        line.pad_to(room);
        push_keys(&mut line, view.painter, colors, keys);
        line.push(&view.fg(colors.dim), &found);
    }
    screen.put_line(area.x, area.y, line);
    draw_scopes(screen, view, rect, typed);
}

fn draw_scopes(screen: &mut Screen, view: &View, search: Rect, typed: &str) {
    if !typed.contains('@') || view.popup.is_some() || view.picker.is_renaming() {
        return;
    }
    let mut line = Line::new(view.painter, search.w);
    let scopes = scope_line_with(&view.query, &view.painter.glyph(Mark::Separator));
    line.push(&view.fg(view.colors.dim), &format!("   {scopes}"));
    screen.put_line(search.x, search.bottom(), line);
}

fn pick_heading(view: &View) -> Option<&'static str> {
    if view.picker.is_deleted_view {
        return Some("Deleted chats");
    }
    if view.is_folder_view() {
        return Some("Where should the new chat start?");
    }
    if view.picker.is_selecting() {
        return Some("Pick chats for a group");
    }
    view.chats.is_empty().then_some("No chats yet")
}

fn draw_heading(screen: &mut Screen, view: &View, layout: &Layout) {
    let y = layout.scope.bottom();
    let bold = format!("{}{BOLD}", view.fg(view.colors.text));
    let tabs = layout.tabs.filter(|_| pick_heading(view).is_none());
    let Some(tabs) = tabs else {
        let mut line = Line::new(view.painter, layout.list.w.saturating_sub(3));
        line.push(&bold, pick_heading(view).unwrap_or_default());
        screen.put_line(layout.list.x + 3, y, line);
        return;
    };
    let tabs = tabs.iter().filter(|rect| rect.w > 0);
    for (rect, (label, tab_view)) in tabs.zip(super::tabs::MANAGER_TABS) {
        let is_active = tab_view == view.picker.current_view();
        let mut name = Line::new(view.painter, rect.w);
        let mut mark = Line::new(view.painter, rect.w);
        match is_active {
            true => name.push(&bold, label),
            false => name.push(&view.fg(view.colors.dim), label),
        }
        if is_active {
            let rule = view.painter.glyph(Mark::Rule).repeat(text::width(label));
            mark.push(&view.fg(view.colors.accent), &rule);
        }
        screen.put_line(rect.x, rect.y, name);
        screen.put_line(rect.x, rect.y + 1, mark);
    }
}

fn draw_side(screen: &mut Screen, view: &View, layout: &Layout, area: Rect) {
    match area.x > layout.list.x {
        true => {
            for y in area.y..area.bottom() {
                let mut cell = Line::new(view.painter, 1);
                cell.push(&view.fg(view.colors.border_footer), pick_rule(view).1);
                screen.put_line(area.x - 3, y, cell);
            }
        }
        false => put_rule(screen, view, area.x, area.y - 1, area.w),
    }
    match (view.is_folder_view(), view.picker.find_selected_set()) {
        (true, _) => draw_manager_folder(screen, view, area),
        (false, Some(set)) => draw_manager_set(screen, view, area, set),
        (false, None) => draw_manager_details(screen, view, area),
    }
}

fn draw_no_sets_yet(screen: &mut Screen, view: &View, area: Rect) {
    let words = [
        "Nothing saved yet",
        "Open the chats you use together, then save them all with one name.",
        "Next time, one Enter opens them again.",
    ];
    let bold = format!("{}{BOLD}", view.fg(view.colors.text));
    let dim = view.fg(view.colors.dim);
    let width = area.w.saturating_sub(4);
    let mut lines: Vec<Line> = Vec::new();
    for (index, words) in words.into_iter().enumerate() {
        let style = if index == 0 { &bold } else { &dim };
        for part in text::wrap(words, width, 3) {
            let mut line = Line::new(view.painter, width);
            line.push(style, &part);
            lines.push(line);
        }
    }
    lines.push(Line::new(view.painter, width));
    let mut keys = Line::new(view.painter, width);
    push_keys(
        &mut keys,
        view.painter,
        view.colors,
        "Ctrl+S save the open tabs",
    );
    lines.push(keys);
    for (row, line) in lines.into_iter().enumerate().take(area.h) {
        screen.put_line(area.x + 3, area.y + row, line);
    }
}

fn draw_nothing_found(screen: &mut Screen, view: &View, area: Rect) {
    let (typed, _) = view.picker.visible_text();
    let (news, enter) = match (view.picker.is_deleted_view, view.is_folder_view()) {
        (true, _) => ("No deleted chat is called", None),
        (false, true) => (
            "There is no folder called",
            looks_like_path(typed).then_some("Enter make it and start a chat there"),
        ),
        (false, false) if view.picker.is_saved_view() => (
            "No saved tabs have",
            Some("Enter look inside every chat for it"),
        ),
        (false, false) => (
            "No chat is called",
            Some("Enter look inside every chat for it"),
        ),
    };
    let esc = match (view.picker.is_deleted_view, view.is_folder_view()) {
        (false, false) => "Esc clear the search",
        (false, true) if view.chats.is_empty() => "Esc close the launcher",
        _ => "Esc back to your chats",
    };
    let mut line = Line::new(view.painter, area.w.saturating_sub(3));
    let style = view.fg(view.colors.text);
    line.push(&style, &format!("{news} "));
    let room = line.count_free_cells();
    line.push_within(&format!("{style}{BOLD}"), typed.trim(), room);
    screen.put_line(area.x + 3, area.y, line);
    let choices = enter.into_iter().chain([esc]);
    for (row, keys) in choices.enumerate().take(area.h.saturating_sub(2)) {
        let mut line = Line::new(view.painter, area.w.saturating_sub(3));
        push_keys(&mut line, view.painter, view.colors, keys);
        screen.put_line(area.x + 3, area.y + 2 + row, line);
    }
}

pub(super) fn draw_manager(screen: &mut Screen, view: &View, layout: &Layout, header: &[String]) {
    if let Some(rect) = layout.header {
        for (row, painted) in header.iter().take(rect.h).enumerate() {
            let mut line = Line::new(view.painter, rect.w);
            line.push_painted(painted);
            screen.put_line(rect.x, rect.y + row, line);
        }
    }
    draw_search(screen, view, layout.search);
    draw_heading(screen, view, layout);
    let is_empty = view.picker.shown_count() == 0;
    match (is_empty, view.picker.has_typed_words()) {
        (true, true) => draw_nothing_found(screen, view, layout.list_area()),
        (true, false) if view.picker.is_saved_view() => {
            draw_no_sets_yet(screen, view, layout.list_area());
        }
        _ => draw_list_rows(screen, view, layout.list_area()),
    }
    if let Some(area) = layout.details {
        draw_side(screen, view, layout, area);
    }
    let footer = layout.footer;
    put_rule(screen, view, footer.x, footer.y, footer.w);
    draw_message(screen, view, layout);
    draw_manager_keys(screen, view, layout.find_hints_row());
}
