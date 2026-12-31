use super::{Popup, PopupKind};
use crate::color::{Rgb, mix, ramp};
use crate::skin::{Colors, Sprite};
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{Line, Rect};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub rows: Vec<String>,
    pub place: Rect,
}

struct Edge<'a> {
    corners: [&'a str; 4],
    top: Vec<&'a str>,
    bottom: Vec<&'a str>,
    sides: Vec<&'a str>,
}

struct Inks {
    background: Rgb,
    text: Rgb,
    dim: Rgb,
    spent_time: Rgb,
    tint: Vec<Rgb>,
}

struct CardPainter<'a> {
    painter: &'a Painter,
    edge: Edge<'a>,
    inks: Inks,
    picture: Option<&'a Sprite>,
    width: usize,
    visible: usize,
    height: usize,
    time_share: f32,
}

fn pick_glyphs<'a>(own: &'a [String], usual: &'a str) -> Vec<&'a str> {
    match own.is_empty() {
        true => vec![usual],
        false => own.iter().map(String::as_str).collect(),
    }
}

fn pick_edge<'a>(painter: &Painter, colors: &'a Colors) -> Edge<'a> {
    if !painter.is_unicode() {
        return Edge {
            corners: ["+"; 4],
            top: vec!["="],
            bottom: vec!["="],
            sides: vec!["|"],
        };
    }
    let own = &colors.notifications;
    let corners = match own.corners.as_slice() {
        [first, second, third, fourth] => [first, second, third, fourth].map(String::as_str),
        _ => ["╭", "╮", "╰", "╯"],
    };
    Edge {
        corners,
        top: pick_glyphs(&own.top, "━"),
        bottom: pick_glyphs(&own.bottom, "━"),
        sides: pick_glyphs(&own.sides, "┃"),
    }
}

fn pick_tint(kind: PopupKind, colors: &Colors) -> Vec<Rgb> {
    let own = &colors.notifications;
    match kind {
        PopupKind::Done => vec![own.done.unwrap_or(colors.label)],
        PopupKind::Problem => vec![own.problem.unwrap_or(colors.accent)],
        PopupKind::Attention if !own.attention.is_empty() => own.attention.clone(),
        PopupKind::Attention if colors.neon.len() > 1 => colors.neon.clone(),
        PopupKind::Attention => vec![colors.accent],
    }
}

fn pick_inks(kind: PopupKind, colors: &Colors) -> Inks {
    let own = &colors.notifications;
    let dim = own.dim.unwrap_or(colors.dim);
    Inks {
        background: own.background.unwrap_or(colors.highlight_bg),
        text: own.text.unwrap_or(colors.text),
        dim,
        spent_time: own.background.map_or(colors.border_footer, |background| {
            mix(background, dim, 0.35)
        }),
        tint: pick_tint(kind, colors),
    }
}

fn pick_mark(kind: PopupKind, painter: &Painter) -> String {
    match kind {
        PopupKind::Done => painter.glyph(Mark::Success),
        PopupKind::Problem => painter.glyph(Mark::Error),
        PopupKind::Attention => painter.glyph(Mark::Attention),
    }
}

fn fills_half(glyph: &str, is_upper: bool) -> bool {
    match glyph {
        "█" => true,
        "▀" => is_upper,
        "▄" => !is_upper,
        _ => false,
    }
}

fn pick_picture<'a>(painter: &Painter, colors: &'a Colors, width: usize) -> Option<&'a Sprite> {
    let picture = colors.notifications.sprite.as_ref()?;
    (painter.is_unicode() && width >= picture.w + 24).then_some(picture)
}

impl CardPainter<'_> {
    fn start_line(&self) -> Line<'_> {
        Line::new(self.painter, self.visible).on_background(self.inks.background)
    }

    fn count_picture_cells(&self) -> usize {
        self.picture.map_or(0, |picture| picture.w + 1)
    }

    fn count_text_cells(&self) -> usize {
        self.width - 4 - self.count_picture_cells()
    }

    fn find_pixel(&self, column: usize, y: usize) -> Option<Rgb> {
        let picture = self.picture?;
        let x = column.checked_sub(1).filter(|x| *x < picture.w)?;
        let y = y.checked_sub((self.height * 2).saturating_sub(picture.h) / 2)?;
        let step = ((1.0 - self.time_share) * 8.0) as usize;
        let frame = picture.frames.get(step % picture.frames.len().max(1))?;
        let pixel = frame.get(y * picture.w + x)?;
        (pixel.3 > 0).then_some(Rgb(pixel.0, pixel.1, pixel.2))
    }

    fn find_picture_cell(
        &self,
        column: usize,
        row: usize,
        (under, edge_ink): (&str, Rgb),
    ) -> Option<(String, &'static str)> {
        let pick_behind = |is_upper: bool| match fills_half(under, is_upper) {
            true => edge_ink,
            false => self.inks.background,
        };
        let (ink, behind, glyph) = match (
            self.find_pixel(column, row * 2),
            self.find_pixel(column, row * 2 + 1),
        ) {
            (Some(upper), Some(lower)) => (upper, lower, "▀"),
            (Some(upper), None) => (upper, pick_behind(false), "▀"),
            (None, Some(lower)) => (lower, pick_behind(true), "▄"),
            (None, None) => return None,
        };
        let style = format!("{}{}", self.painter.bg(behind), self.painter.fg(ink));
        Some((style, glyph))
    }

    fn find_tint_at(&self, column: usize) -> Rgb {
        let share = column as f32 / (self.width - 1) as f32;
        ramp(&self.inks.tint, share)
    }

    fn find_edge_glyph(&self, row: usize, column: usize) -> &str {
        let [top_left, top_right, bottom_left, bottom_right] = self.edge.corners;
        let (left, right, flat) = match row {
            0 => (top_left, top_right, &self.edge.top),
            _ => (bottom_left, bottom_right, &self.edge.bottom),
        };
        match column {
            0 => left,
            _ if column == self.width - 1 => right,
            _ => flat[(column - 1) % flat.len()],
        }
    }

    fn paint_edge(&self, row: usize, find_ink: impl Fn(usize) -> Rgb) -> String {
        let mut line = self.start_line();
        for column in 0..self.visible {
            let (edge, ink) = (self.find_edge_glyph(row, column), find_ink(column));
            let (style, glyph) = self
                .find_picture_cell(column, row, (edge, ink))
                .unwrap_or_else(|| (self.painter.fg(ink), edge));
            line.push(&style, glyph);
        }
        line.finish()
    }

    fn paint_top(&self) -> String {
        self.paint_edge(0, |column| self.find_tint_at(column))
    }

    fn paint_bottom(&self) -> String {
        let lit = ((self.width - 2) as f32 * self.time_share).ceil() as usize;
        self.paint_edge(self.height - 1, |column| {
            let is_spent = column > lit && column < self.width - 1;
            match is_spent {
                true => self.inks.spent_time,
                false => self.find_tint_at(column),
            }
        })
    }

    fn push_cells(&self, line: &mut Line, style: &str, content: &str) {
        line.push(style, &text::take_cells(content, line.count_free_cells()));
    }

    fn paint_row(&self, row: usize, style: &str, content: &str) -> String {
        let mut line = self.start_line();
        let side = self.edge.sides[(row - 1) % self.edge.sides.len()];
        let inside = text::clip(content, self.count_text_cells());
        let gap = " ".repeat(self.count_text_cells() + 1 - text::width(&inside));
        self.push_cells(&mut line, &self.painter.fg(self.find_tint_at(0)), side);
        for column in 1..=self.count_picture_cells() {
            let (style, glyph) = self
                .find_picture_cell(column, row, (" ", self.inks.background))
                .unwrap_or((String::new(), " "));
            self.push_cells(&mut line, &style, glyph);
        }
        self.push_cells(&mut line, style, &format!(" {inside}{gap}"));
        let last = self.painter.fg(self.find_tint_at(self.width - 1));
        self.push_cells(&mut line, &last, side);
        line.finish()
    }
}

fn list_lines(popup: &Popup, card: &CardPainter) -> Vec<(String, String)> {
    let painter = card.painter;
    let title = format!("{} {}", pick_mark(popup.kind, painter), popup.title);
    let mut lines = vec![(format!("{}{BOLD}", painter.fg(card.find_tint_at(0))), title)];
    let body = text::wrap(&popup.text, card.count_text_cells() - 2, 5);
    lines.extend(
        body.iter()
            .map(|line| (painter.fg(card.inks.text), format!("  {line}"))),
    );
    let help = match popup.tab {
        Some(_) => "F2 then n opens it, or click",
        None => popup.help.as_str(),
    };
    if !help.is_empty() {
        lines.push((painter.fg(card.inks.dim), format!("  {help}")));
    }
    let fewest = card.picture.map_or(0, |picture| picture.h.div_ceil(2));
    lines.resize_with(lines.len().max(fewest.saturating_sub(2)), Default::default);
    lines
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
    let mut card = CardPainter {
        painter,
        edge: pick_edge(painter, colors),
        inks: pick_inks(popup.kind, colors),
        picture: pick_picture(painter, colors, width),
        width,
        visible: shown,
        height: 0,
        time_share,
    };
    let lines = list_lines(popup, &card);
    card.height = lines.len() + 2;
    let mut rows = vec![card.paint_top()];
    rows.extend(
        lines
            .iter()
            .enumerate()
            .map(|(index, (style, content))| card.paint_row(index + 1, style, content)),
    );
    rows.push(card.paint_bottom());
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
