use std::ops::Range;

use super::report::needs_answer;
use crate::features::tab_status::hook::TabState;
use crate::skin::Colors;
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::Line;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarTab {
    pub id: u64,
    pub name: String,
    pub state: TabState,
    pub is_seen: bool,
    pub has_ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTarget {
    Home,
    Tab(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarView {
    pub tabs: Vec<BarTab>,
    pub selected: BarTarget,
    pub hint: String,
}

pub struct PaintedBar {
    pub text: String,
    pub zones: Vec<(Range<usize>, BarTarget)>,
}

fn find_mark(tab: &BarTab, colors: &Colors, painter: &Painter) -> Option<(String, String)> {
    let is_unicode = painter.is_unicode();
    let pick = |unicode: &str, ascii: &str| match is_unicode {
        true => unicode.to_string(),
        false => ascii.to_string(),
    };
    let accent = format!("{}{BOLD}", painter.fg(colors.accent));
    match &tab.state {
        _ if tab.has_ended => Some((accent, pick("■", "#"))),
        TabState::Failed => Some((accent, "!".to_string())),
        state if needs_answer(state) => Some((accent, "?".to_string())),
        TabState::Working => Some((painter.fg(colors.label), pick("●", "*"))),
        TabState::YourTurn if !tab.is_seen => {
            Some((painter.fg(colors.label), painter.glyph(Mark::Ok)))
        }
        _ => None,
    }
}

struct Label {
    target: BarTarget,
    mark: Option<(String, String)>,
    name: String,
}

impl Label {
    fn width(&self) -> usize {
        let mark = self
            .mark
            .as_ref()
            .map_or(0, |(_, glyph)| text::width(glyph) + 1);
        mark + text::width(&self.name) + 2
    }
}

fn list_labels(
    view: &BarView,
    name_cells: usize,
    colors: &Colors,
    painter: &Painter,
) -> Vec<Label> {
    let home = Label {
        target: BarTarget::Home,
        mark: None,
        name: "Home".to_string(),
    };
    let tabs = view.tabs.iter().enumerate().map(|(index, tab)| Label {
        target: BarTarget::Tab(tab.id),
        mark: find_mark(tab, colors, painter),
        name: format!("{} {}", index + 1, text::clip(&tab.name, name_cells)),
    });
    std::iter::once(home).chain(tabs).collect()
}

fn measure_labels(labels: &[Label]) -> usize {
    labels.iter().map(|label| label.width() + 1).sum()
}

fn fit_labels(view: &BarView, cells: usize, colors: &Colors, painter: &Painter) -> Vec<Label> {
    let mut labels = (6..=28)
        .rev()
        .map(|name_cells| list_labels(view, name_cells, colors, painter))
        .find(|labels| measure_labels(labels) <= cells)
        .unwrap_or_else(|| list_labels(view, 6, colors, painter));
    while measure_labels(&labels) > cells && labels.len() > 2 {
        let is_second_selected = labels[1].target == view.selected;
        match is_second_selected {
            true => labels.pop(),
            false => Some(labels.remove(1)),
        };
    }
    labels
}

pub fn paint_bar(view: &BarView, width: usize, colors: &Colors, painter: &Painter) -> PaintedBar {
    let dim = painter.fg(colors.dim);
    let hint_cells = text::width(&view.hint) + 2;
    let has_hint = !view.hint.is_empty() && width >= hint_cells + 20;
    let cells = match has_hint {
        true => width - hint_cells,
        false => width,
    };
    let mut line = Line::new(painter, width);
    let mut zones = Vec::new();
    for label in fit_labels(view, cells, colors, painter) {
        let is_selected = label.target == view.selected;
        let background = match is_selected {
            true => painter.bg(colors.highlight_bg),
            false => String::new(),
        };
        let name_style = match is_selected {
            true => format!("{background}{}{BOLD}", painter.fg(colors.accent)),
            false => painter.fg(colors.text),
        };
        let start = line.count_used_cells();
        line.push(&background, " ");
        if let Some((style, glyph)) = &label.mark {
            line.push(&format!("{background}{style}"), &format!("{glyph} "));
        }
        line.push(&name_style, &label.name);
        line.push(&background, " ");
        zones.push((start..line.count_used_cells(), label.target));
        line.push(&dim, if painter.is_unicode() { "│" } else { "|" });
    }
    if has_hint {
        line.pad_to(width - hint_cells);
        line.push(&dim, &format!(" {} ", view.hint));
    }
    PaintedBar {
        text: line.finish(),
        zones,
    }
}

pub fn find_bar_target(zones: &[(Range<usize>, BarTarget)], col: usize) -> Option<BarTarget> {
    zones
        .iter()
        .find(|(cells, _)| cells.contains(&col))
        .map(|(_, target)| *target)
}
