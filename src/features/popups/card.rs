use super::{Popup, PopupKind};
use crate::color::Rgb;
use crate::skin::Colors;
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{Line, Rect};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub rows: Vec<String>,
    pub place: Rect,
}

struct Edge {
    corners: [&'static str; 4],
    flat: &'static str,
    side: &'static str,
}

struct CardPainter<'a> {
    painter: &'a Painter,
    colors: &'a Colors,
    edge: Edge,
    tint: Vec<Rgb>,
    width: usize,
    visible: usize,
}

fn pick_edge(painter: &Painter) -> Edge {
    match painter.is_unicode() {
        true => Edge {
            corners: ["╭", "╮", "╰", "╯"],
            flat: "━",
            side: "┃",
        },
        false => Edge {
            corners: ["+"; 4],
            flat: "=",
            side: "|",
        },
    }
}

fn pick_tint(kind: PopupKind, colors: &Colors) -> Vec<Rgb> {
    match kind {
        PopupKind::Done => vec![colors.label],
        PopupKind::Problem => vec![colors.accent],
        PopupKind::Attention if colors.neon.len() > 1 => colors.neon.clone(),
        PopupKind::Attention => vec![colors.accent],
    }
}

fn pick_mark(kind: PopupKind, painter: &Painter) -> String {
    match kind {
        PopupKind::Done => painter.glyph(Mark::Success),
        PopupKind::Problem => painter.glyph(Mark::Error),
        PopupKind::Attention => "!".to_string(),
    }
}

impl CardPainter<'_> {
    fn start_line(&self) -> Line<'_> {
        Line::new(self.painter, self.visible).on_background(self.colors.highlight_bg)
    }

    fn first_tint(&self) -> String {
        self.painter.fg(self.tint[0])
    }

    fn last_tint(&self) -> String {
        self.painter.fg(self.tint[self.tint.len() - 1])
    }

    fn paint_top(&self) -> String {
        let [left, right, ..] = self.edge.corners;
        let bar = format!("{left}{}{right}", self.edge.flat.repeat(self.width - 2));
        let mut line = self.start_line();
        line.push_gradient("", &text::take_cells(&bar, self.visible), &self.tint);
        line.finish()
    }

    fn paint_bottom(&self, time_share: f32) -> String {
        let [_, _, left, right] = self.edge.corners;
        let inner = self.width - 2;
        let lit = (inner as f32 * time_share).ceil() as usize;
        let mut line = self.start_line();
        let quiet = self.painter.fg(self.colors.border_footer);
        let flat = |cells: usize| self.edge.flat.repeat(cells);
        self.push_cells(&mut line, &self.first_tint(), left);
        self.push_cells(&mut line, &self.first_tint(), &flat(lit.min(inner)));
        self.push_cells(&mut line, &quiet, &flat(inner.saturating_sub(lit)));
        self.push_cells(&mut line, &self.last_tint(), right);
        line.finish()
    }

    fn push_cells(&self, line: &mut Line, style: &str, content: &str) {
        line.push(style, &text::take_cells(content, line.count_free_cells()));
    }

    fn paint_row(&self, style: &str, content: &str) -> String {
        let mut line = self.start_line();
        let inside = text::clip(content, self.width - 4);
        let gap = " ".repeat(self.width - 3 - text::width(&inside));
        self.push_cells(&mut line, &self.first_tint(), self.edge.side);
        self.push_cells(&mut line, style, &format!(" {inside}{gap}"));
        self.push_cells(&mut line, &self.last_tint(), self.edge.side);
        line.finish()
    }
}

pub(super) fn paint_card(
    popup: &Popup,
    width: usize,
    visible: usize,
    cols: usize,
    top: usize,
    time_share: f32,
    (colors, painter): (&Colors, &Painter),
) -> Card {
    let shown = visible.min(width);
    let card = CardPainter {
        painter,
        colors,
        edge: pick_edge(painter),
        tint: pick_tint(popup.kind, colors),
        width,
        visible: shown,
    };
    let title = format!("{} {}", pick_mark(popup.kind, painter), popup.title);
    let title_style = format!("{}{BOLD}", card.first_tint());
    let mut rows = vec![card.paint_top(), card.paint_row(&title_style, &title)];
    let body = text::wrap(&popup.text, width - 6, 5);
    rows.extend(
        body.iter()
            .map(|line| card.paint_row(&painter.fg(colors.text), &format!("  {line}"))),
    );
    let help = match popup.tab {
        Some(_) => "F2 then n opens it, or click",
        None => popup.help.as_str(),
    };
    if !help.is_empty() {
        rows.push(card.paint_row(&painter.fg(colors.dim), &format!("  {help}")));
    }
    rows.push(card.paint_bottom(time_share));
    Card {
        place: Rect {
            x: cols - visible.min(cols),
            y: top,
            w: shown,
            h: rows.len(),
        },
        rows,
    }
}
