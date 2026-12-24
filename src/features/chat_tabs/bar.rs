use std::ops::Range;

use super::report::needs_answer;
use crate::color::{Rgb, mix};
use crate::features::panel::{measure_keys, push_keys};
use crate::features::tab_status::hook::TabState;
use crate::skin::Colors;
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::Line;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarTab {
    pub id: u64,
    pub number: usize,
    pub name: String,
    pub state: TabState,
    pub is_seen: bool,
    pub has_ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTarget {
    Home,
    Tab(u64),
    Key(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarView {
    pub tabs: Vec<Vec<BarTab>>,
    pub selected: BarTarget,
    pub face: String,
    pub keys: String,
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

struct Part {
    target: BarTarget,
    mark: Option<(String, String)>,
    name: String,
}

struct Label {
    numbers: String,
    parts: Vec<Part>,
}

impl Label {
    fn width(&self) -> usize {
        let parts: usize = self
            .parts
            .iter()
            .map(|part| {
                let mark = part.mark.as_ref();
                mark.map_or(0, |(_, glyph)| text::width(glyph) + 1) + text::width(&part.name)
            })
            .sum();
        text::width(&self.numbers) + parts + 3 * self.parts.len().saturating_sub(1) + 2
    }

    fn contains(&self, target: BarTarget) -> bool {
        self.parts.iter().any(|part| part.target == target)
    }
}

fn build_label(tabs: &[BarTab], name_cells: usize, colors: &Colors, painter: &Painter) -> Label {
    let is_merged = tabs.len() > 1;
    let numbers: Vec<String> = tabs.iter().map(|tab| tab.number.to_string()).collect();
    let parts = tabs.iter().map(|tab| {
        let name = text::clip(&tab.name, name_cells);
        Part {
            target: BarTarget::Tab(tab.id),
            mark: find_mark(tab, colors, painter),
            name: match is_merged {
                true => name,
                false => format!("{} {name}", tab.number),
            },
        }
    });
    Label {
        numbers: match is_merged {
            true => format!("{} ", numbers.join("+")),
            false => String::new(),
        },
        parts: parts.collect(),
    }
}

fn list_labels(
    view: &BarView,
    name_cells: usize,
    colors: &Colors,
    painter: &Painter,
) -> Vec<Label> {
    let home = Label {
        numbers: String::new(),
        parts: vec![Part {
            target: BarTarget::Home,
            mark: None,
            name: "Home".to_string(),
        }],
    };
    let tabs = view
        .tabs
        .iter()
        .map(|tabs| build_label(tabs, name_cells, colors, painter));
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
        let is_second_selected = labels[1].contains(view.selected);
        match is_second_selected {
            true => labels.pop(),
            false => Some(labels.remove(1)),
        };
    }
    labels
}

pub fn pick_split_color(colors: &Colors) -> Rgb {
    mix(colors.border_list, colors.background, 0.45)
}

struct BarPainter<'a> {
    line: Line<'a>,
    zones: Vec<(Range<usize>, BarTarget)>,
    selected: BarTarget,
    colors: &'a Colors,
    painter: &'a Painter,
}

impl BarPainter<'_> {
    fn pick_background(&self, is_selected: bool) -> String {
        match is_selected {
            true => self.painter.bg(self.colors.background),
            false => String::new(),
        }
    }

    fn pick_rule(&self) -> &'static str {
        match self.painter.is_unicode() {
            true => "│",
            false => "|",
        }
    }

    fn paint_part(&mut self, part: &Part, background: &str) {
        let name_style = match part.target == self.selected {
            true => format!("{background}{}{BOLD}", self.painter.fg(self.colors.accent)),
            false => format!("{background}{}", self.painter.fg(self.colors.dim)),
        };
        if let Some((style, glyph)) = &part.mark {
            self.line
                .push(&format!("{background}{style}"), &format!("{glyph} "));
        }
        self.line.push(&name_style, &part.name);
        self.line.push(background, " ");
    }

    fn paint_label(&mut self, label: &Label) {
        let background = self.pick_background(label.contains(self.selected));
        let soft = format!(
            "{background}{}",
            self.painter.fg(pick_split_color(self.colors))
        );
        let number_style = format!("{background}{}", self.painter.fg(self.colors.dim));
        for (index, part) in label.parts.iter().enumerate() {
            let start = self.line.count_used_cells();
            if index > 0 {
                self.line.push(&soft, self.pick_rule());
            }
            self.line.push(&background, " ");
            if index == 0 {
                self.line.push(&number_style, &label.numbers);
            }
            self.paint_part(part, &background);
            self.zones
                .push((start..self.line.count_used_cells(), part.target));
        }
        self.line.push("", " ");
    }
}

fn list_key_zones(keys: &str, first: usize, painter: &Painter) -> Vec<(Range<usize>, BarTarget)> {
    let mut start = first;
    let mut zones = Vec::new();
    for part in keys.split("   ") {
        let end = start + measure_keys(painter, part);
        let key = part.chars().next().map(BarTarget::Key);
        zones.extend(key.map(|key| (start..end, key)));
        start = end + 3;
    }
    zones
}

pub fn paint_bar(view: &BarView, width: usize, colors: &Colors, painter: &Painter) -> PaintedBar {
    let gap = if view.keys.is_empty() || view.face.is_empty() {
        1
    } else {
        4
    };
    let side_cells = text::width(&view.face) + gap + measure_keys(painter, &view.keys);
    let has_side = side_cells > 1 && width >= side_cells + 20;
    let cells = match has_side {
        true => width - side_cells - 1,
        false => width,
    };
    let strip = mix(colors.highlight_bg, colors.background, 0.5);
    let mut bar = BarPainter {
        line: Line::new(painter, width).on_background(strip),
        zones: Vec::new(),
        selected: view.selected,
        colors,
        painter,
    };
    for label in fit_labels(view, cells, colors, painter) {
        bar.paint_label(&label);
    }
    if has_side {
        bar.line.pad_to(width - side_cells);
        bar.line.push(&painter.fg(colors.accent), &view.face);
        bar.line.push("", &" ".repeat(gap - 1));
        let first = bar.line.count_used_cells();
        push_keys(&mut bar.line, painter, colors, &view.keys);
        bar.zones.extend(list_key_zones(&view.keys, first, painter));
    }
    PaintedBar {
        text: bar.line.finish(),
        zones: bar.zones,
    }
}

pub fn find_bar_target(zones: &[(Range<usize>, BarTarget)], col: usize) -> Option<BarTarget> {
    zones
        .iter()
        .find(|(cells, _)| cells.contains(&col))
        .map(|(_, target)| *target)
}
