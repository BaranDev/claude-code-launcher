use crate::term::{BOLD, Painter};
use crate::text;
use crate::ui::{Line, Rect, Screen};

use super::directory::PickerView;
use super::render::View;

pub(super) const TAB_HEIGHT: usize = 2;
const TAB_GAP: usize = 1;
const TABS: [(&str, PickerView); 2] = [
    ("All Chats", PickerView::Chats),
    ("Folder View", PickerView::Directory),
];
pub(super) const MANAGER_TABS: [(&str, PickerView); 3] = [
    ("Your chats", PickerView::Chats),
    ("By folder", PickerView::Directory),
    ("Saved tabs", PickerView::SavedTabs),
];

pub(super) fn find_manager_tab_rects(x: usize, y: usize) -> [Rect; 3] {
    let w = text::width(MANAGER_TABS[0].0);
    [0, 1, 2].map(|slot| Rect {
        x: x + slot * (w + 3),
        y,
        w,
        h: 2,
    })
}

struct TabGlyphs {
    top_left: &'static str,
    top_right: &'static str,
    side: &'static str,
    rule: &'static str,
    open_left: &'static str,
    open_right: &'static str,
    seat: &'static str,
}

fn pick_tab_glyphs(painter: &Painter) -> TabGlyphs {
    if !painter.is_unicode() {
        return TabGlyphs {
            top_left: "+",
            top_right: "+",
            side: "|",
            rule: "-",
            open_left: "+",
            open_right: "+",
            seat: "+",
        };
    }
    TabGlyphs {
        top_left: "╭",
        top_right: "╮",
        side: "│",
        rule: "─",
        open_left: "┘",
        open_right: "└",
        seat: "┴",
    }
}

pub(super) fn find_tab_rects(list: Rect) -> Option<[Rect; 3]> {
    if list.h < TAB_HEIGHT + 5 {
        return None;
    }
    let mut x = list.x + 1;
    let mut rects = [Rect::default(); 3];
    for (slot, (label, _)) in TABS.iter().enumerate() {
        let w = text::width(label) + 4;
        rects[slot] = Rect {
            x,
            y: list.y,
            w,
            h: TAB_HEIGHT,
        };
        x += w + TAB_GAP;
    }
    let strip_end = x - TAB_GAP;
    (strip_end < list.x + list.w).then_some(rects)
}

pub(super) fn lift_list_below_tabs(list: Rect) -> Rect {
    Rect {
        y: list.y + TAB_HEIGHT,
        h: list.h - TAB_HEIGHT,
        ..list
    }
}

pub(super) fn view_at(rects: Option<[Rect; 3]>, col: usize, row: usize) -> Option<PickerView> {
    let rects = rects?;
    let slot = rects.iter().position(|rect| rect.contains(col, row))?;
    Some(MANAGER_TABS[slot].1)
}

pub(super) fn draw_tabs(
    screen: &mut Screen,
    view: &View,
    rects: [Rect; 3],
    list: Rect,
    title: &str,
) {
    let glyphs = pick_tab_glyphs(view.painter);
    let border = view.fg(view.colors.border_list);
    for (slot, (label, tab_view)) in TABS.iter().enumerate() {
        let rect = rects[slot];
        let is_active = *tab_view == view.picker.current_view();
        let inner = rect.w - 2;
        let mut top = Line::new(view.painter, rect.w);
        top.push(&border, glyphs.top_left);
        top.push(&border, &glyphs.rule.repeat(inner));
        top.push(&border, glyphs.top_right);
        screen.put_line(rect.x, rect.y, top);
        let label_style = match is_active {
            true => format!("{}{BOLD}", view.fg(view.colors.accent)),
            false => view.fg(view.colors.dim),
        };
        let mut middle = Line::new(view.painter, rect.w);
        middle.push(&border, glyphs.side);
        middle.push("", " ");
        middle.push(&label_style, label);
        middle.push("", " ");
        middle.push(&border, glyphs.side);
        screen.put_line(rect.x, rect.y + 1, middle);
    }
    draw_junction(screen, view, rects, list, title);
}

fn draw_junction(screen: &mut Screen, view: &View, rects: [Rect; 3], list: Rect, title: &str) {
    let glyphs = pick_tab_glyphs(view.painter);
    let border = view.fg(view.colors.border_list);
    let inner_x = list.x + 1;
    let right = list.x + list.w - 1;
    let width = right - inner_x;
    screen.clear_area(Rect {
        x: inner_x,
        y: list.y,
        w: width,
        h: 1,
    });
    let mut line = Line::new(view.painter, width);
    let mut column = inner_x;
    for (slot, (_, tab_view)) in TABS.iter().enumerate() {
        let rect = rects[slot];
        line.push(&border, &glyphs.rule.repeat(rect.x - column));
        let inner = rect.w - 2;
        match *tab_view == view.picker.current_view() {
            true => {
                line.push(&border, glyphs.open_left);
                line.push("", &" ".repeat(inner));
                line.push(&border, glyphs.open_right);
            }
            false => {
                line.push(&border, glyphs.seat);
                line.push(&border, &glyphs.rule.repeat(inner));
                line.push(&border, glyphs.seat);
            }
        }
        column = rect.x + rect.w;
    }
    let free = right - column;
    let title_w = text::width(title);
    match title_w <= free && title_w > 0 {
        true => {
            let before = (free - title_w) / 2;
            line.push(&border, &glyphs.rule.repeat(before));
            line.push(&format!("{}{BOLD}", view.fg(view.colors.accent)), title);
            line.push(&border, &glyphs.rule.repeat(free - before - title_w));
        }
        false => line.push(&border, &glyphs.rule.repeat(free)),
    }
    screen.put_line(inner_x, list.y, line);
}
