use super::keys::MouseReport;
use crate::color::Rgb;
use crate::features::chat_wrap::render::{Frame, PaintedCell};
use crate::features::chat_wrap::screen::CellText;
use crate::ui::Rect;

pub const MOST_PANES: usize = 4;

#[derive(Default)]
pub struct HeldPane(Option<u64>);

impl HeldPane {
    pub fn follow(&mut self, panes: &[(u64, Rect)], report: MouseReport) -> Option<(u64, Rect)> {
        let (col, row) = report.find_cell();
        let under_pointer = panes
            .iter()
            .find(|(_, pane)| pane.contains(col, row))
            .copied();
        let is_drag = report.button & 32 != 0 && report.button & 3 != 3;
        let is_button = report.button & (32 | 64) == 0;
        let held = match (report.is_press, is_drag) {
            (false, _) => self.0.take(),
            (true, true) => self.0,
            (true, false) => None,
        };
        if report.is_press && is_button {
            self.0 = under_pointer.map(|(id, _)| id);
        }
        panes
            .iter()
            .find(|(id, _)| Some(*id) == held)
            .copied()
            .or(under_pointer)
    }
}

fn split_columns(area: Rect) -> [Rect; 2] {
    let left = area.w.saturating_sub(1) / 2;
    [
        Rect { w: left, ..area },
        Rect {
            x: area.x + left + 1,
            w: area.w.saturating_sub(left + 1),
            ..area
        },
    ]
}

fn split_rows(area: Rect) -> [Rect; 2] {
    let top = area.h.saturating_sub(1) / 2;
    [
        Rect { h: top, ..area },
        Rect {
            y: area.y + top + 1,
            h: area.h.saturating_sub(top + 1),
            ..area
        },
    ]
}

pub fn place_panes(count: usize, area: Rect) -> Vec<Rect> {
    let [left, right] = split_columns(area);
    match count {
        0 | 1 => vec![area],
        2 => vec![left, right],
        3 => {
            let [top, bottom] = split_rows(right);
            vec![left, top, bottom]
        }
        _ => {
            let [left_top, left_bottom] = split_rows(left);
            let [right_top, right_bottom] = split_rows(right);
            vec![left_top, right_top, left_bottom, right_bottom]
        }
    }
}

pub fn has_room_for(count: usize, area: Rect) -> bool {
    place_panes(count, area)
        .iter()
        .all(|pane| pane.w >= 40 && pane.h >= 8)
}

pub fn cut_backdrop(backdrop: &[Rgb], cols: usize, pane: Rect) -> Vec<Rgb> {
    (pane.y..pane.y + pane.h)
        .flat_map(|row| {
            let start = row * cols + pane.x;
            backdrop
                .get(start..start + pane.w)
                .unwrap_or_default()
                .to_vec()
        })
        .collect()
}

pub fn build_empty_frame(cols: u16, rows: u16, backdrop: &[Rgb], rule: Rgb) -> Frame {
    let cells = (0..usize::from(cols) * usize::from(rows))
        .map(|index| PaintedCell {
            text: CellText::One(' '),
            fg: rule,
            bg: backdrop.get(index).copied().unwrap_or(rule),
            is_bold: false,
            is_italic: false,
            is_underlined: false,
            is_wide_spacer: false,
            link: None,
        })
        .collect();
    Frame { cols, rows, cells }
}

pub fn copy_frame(target: &mut Frame, source: Frame, left: usize, top: usize) {
    let width = usize::from(target.cols);
    let columns = usize::from(source.cols).max(1);
    for (index, cell) in source.cells.into_iter().enumerate() {
        let (col, row) = (left + index % columns, top + index / columns);
        if col >= width {
            continue;
        }
        if let Some(slot) = target.cells.get_mut(row * width + col) {
            *slot = cell;
        }
    }
}

pub fn draw_rules(target: &mut Frame, panes: &[Rect], is_unicode: bool) {
    let width = usize::from(target.cols);
    let gap_col = panes.first().map_or(0, |pane| pane.x + pane.w);
    let (side, flat) = match is_unicode {
        true => ('│', '─'),
        false => ('|', '-'),
    };
    for (index, cell) in target.cells.iter_mut().enumerate().skip(width) {
        let (col, row) = (index % width, index / width);
        if panes.iter().any(|pane| pane.contains(col, row)) {
            continue;
        }
        cell.text = CellText::One(if col == gap_col { side } else { flat });
    }
}
