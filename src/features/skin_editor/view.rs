use super::doc::{EditorDoc, read_value};
use super::leave_prompt::describe_leave_prompt;
use super::preview::{PreviewSize, build_preview_lines};
use super::rows::{Row, find_selected_row, list_rows};
use super::sections::{SCENE_SECTION, list_sections};
use super::state::{EditorState, Pane};
use super::view_fields::{can_show_swatches, format_shown_value, list_swatch_colors};
use crate::features::panel::{is_too_small, place_too_small_message};
use crate::skin::Colors;
use crate::term::{BOLD, Mark, Painter};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

pub const CLAUDE_LINE: &str =
    "Looks too complex? Have Claude create a Claude Launcher skin for you.";
const SECTIONS_WIDTH: usize = 20;
const LABEL_WIDTH: usize = 22;
const HINT_ROWS: usize = 4;
const PNG_LABEL: &str = "PNG path  ";

struct Layout {
    sections: Rect,
    fields: Option<Rect>,
    preview: Option<Rect>,
}

fn build_layout(state: &EditorState, size: (usize, usize)) -> Layout {
    let body_h = size.1 - HINT_ROWS - 1;
    let rect = |x: usize, w: usize| Rect {
        x,
        y: 1,
        w,
        h: body_h,
    };
    let sections = rect(0, SECTIONS_WIDTH);
    let rest = size.0 - SECTIONS_WIDTH;
    if size.0 >= 120 {
        let preview_w = (rest * 2 / 5).min(80);
        return Layout {
            sections,
            fields: Some(rect(SECTIONS_WIDTH, rest - preview_w)),
            preview: Some(rect(size.0 - preview_w, preview_w)),
        };
    }
    match state.is_preview_open {
        true => Layout {
            sections,
            fields: None,
            preview: Some(rect(SECTIONS_WIDTH, rest)),
        },
        false => Layout {
            sections,
            fields: Some(rect(SECTIONS_WIDTH, rest)),
            preview: None,
        },
    }
}

struct Drawing<'a> {
    state: &'a EditorState,
    doc: &'a EditorDoc,
    colors: &'a Colors,
    painter: &'a Painter,
    screen: Screen,
}

impl<'a> Drawing<'a> {
    fn draw_frame(&mut self, rect: Rect, label: &str, is_focused: bool) {
        let border = match is_focused {
            true => self.colors.border_search,
            false => self.colors.border_details,
        };
        let style = BoxStyle {
            border,
            label,
            label_color: self.colors.label,
        };
        self.screen.draw_box(self.painter, rect, &style);
    }

    fn pointer(&self, is_selected: bool) -> String {
        match is_selected {
            true => format!("{} ", self.painter.glyph(Mark::Pointer)),
            false => "  ".to_string(),
        }
    }

    fn draw_sections(&mut self, rect: Rect) {
        let is_focused = self.state.pane == Pane::Sections;
        self.draw_frame(rect, " Sections ", is_focused);
        let inner = rect.inner();
        for (index, section) in list_sections().iter().enumerate().take(inner.h) {
            let is_selected = index == self.state.section;
            let color = match is_selected {
                true => self.colors.label,
                false => self.colors.text,
            };
            let mut line = Line::new(self.painter, inner.w);
            line.push(&self.painter.fg(color), &self.pointer(is_selected));
            let style = match is_selected {
                true => format!("{}{BOLD}", self.painter.fg(color)),
                false => self.painter.fg(color),
            };
            line.push(&style, section.name);
            self.screen.put_line(inner.x, inner.y + index, line);
        }
    }

    fn keep_typed_tail(&self, typed: &str, room: usize) -> String {
        let room = match self.painter.is_unicode() {
            true => room,
            false => room.saturating_sub(2),
        };
        text::keep_path_end(&format!("{typed}_"), room)
    }

    fn describe_value(
        &self,
        row: &Row,
        is_selected: bool,
        room: usize,
    ) -> (String, Vec<crate::color::Rgb>) {
        if let (true, Some(typed)) = (is_selected, &self.state.import_path) {
            let tail = self.keep_typed_tail(typed, room.saturating_sub(PNG_LABEL.len()));
            return (format!("{PNG_LABEL}{tail}"), Vec::new());
        }
        if let (true, Some(input)) = (is_selected, &self.state.input) {
            return (self.keep_typed_tail(input, room), Vec::new());
        }
        if let Row::Layer(_, kind) = row {
            return ((*kind).to_string(), Vec::new());
        }
        let Some(field) = row.find_field() else {
            return (String::new(), Vec::new());
        };
        let value = read_value(self.doc, &row.read_path());
        let swatches = match can_show_swatches(self.painter) {
            true => list_swatch_colors(value.as_ref(), &field.kind),
            false => Vec::new(),
        };
        (format_shown_value(value.as_ref(), &field.kind), swatches)
    }

    fn describe_label(&self, row: &Row) -> String {
        match row {
            Row::Field(field) | Row::LayerField(_, field) => field.label.to_string(),
            Row::Layer(at, _) => format!("Layer {}", at + 1),
            Row::Save => format!("Save as {}.cclskin", self.doc.name),
        }
    }

    fn build_row_line(&self, row: &Row, is_selected: bool, width: usize) -> Line<'a> {
        let color = match is_selected {
            true => self.colors.label,
            false => self.colors.text,
        };
        let mut line = Line::new(self.painter, width);
        line.push(&self.painter.fg(color), &self.pointer(is_selected));
        let label = self.describe_label(row);
        let label_cells = match row {
            Row::Save => width,
            _ => LABEL_WIDTH,
        };
        line.push_within(&self.painter.fg(color), &label, label_cells);
        let value_start = self.pointer(false).len() + LABEL_WIDTH + 1;
        line.pad_to(value_start);
        let (shown, swatches) =
            self.describe_value(row, is_selected, width.saturating_sub(value_start));
        line.push(
            &self.painter.fg(self.colors.dim),
            &self.painter.plain(&shown),
        );
        if !swatches.is_empty() {
            line.push("", " ");
        }
        for swatch in swatches.iter().take(6) {
            line.push(&self.painter.bg(*swatch), "  ");
        }
        line
    }

    fn draw_fields(&mut self, rect: Rect) {
        let is_focused = self.state.pane == Pane::Fields;
        let name = list_sections()[self.state.section].name;
        let label = match self.state.open_layer {
            Some(at) => format!(" Layer {} ", at + 1),
            None => format!(" {name} "),
        };
        self.draw_frame(rect, &label, is_focused);
        let inner = rect.inner();
        let rows = list_rows(self.state, self.doc);
        if rows.is_empty() {
            let mut line = Line::new(self.painter, inner.w);
            line.push(&self.painter.fg(self.colors.dim), "Nothing here yet.");
            self.screen.put_line(inner.x, inner.y, line);
            return;
        }
        let start = (self.state.field + 1).saturating_sub(inner.h);
        for (offset, row) in rows.iter().skip(start).take(inner.h).enumerate() {
            let is_selected = start + offset == self.state.field;
            let line = self.build_row_line(row, is_selected, inner.w);
            self.screen.put_line(inner.x, inner.y + offset, line);
        }
        if self.state.section == SCENE_SECTION && self.state.open_layer.is_none() {
            self.draw_layer_hint(rect, rows.len());
        }
    }

    fn draw_layer_hint(&mut self, rect: Rect, row_count: usize) {
        let inner = rect.inner();
        if row_count >= inner.h {
            return;
        }
        let mut line = Line::new(self.painter, inner.w);
        line.push(
            &self.painter.fg(self.colors.dim),
            "  n adds a layer, Enter opens the selected one",
        );
        self.screen.put_line(inner.x, inner.y + row_count, line);
    }

    fn draw_preview(&mut self, rect: Rect) {
        self.draw_frame(rect, " Preview ", false);
        let inner = rect.inner();
        let size = PreviewSize {
            width: inner.w,
            height: inner.h,
        };
        let lines = build_preview_lines(
            self.doc,
            &self.state.cache_dir,
            self.painter,
            self.colors,
            size,
        );
        for (offset, line) in lines.into_iter().enumerate().take(inner.h) {
            self.screen.put(inner.x, inner.y + offset, inner.w, line);
        }
    }

    fn draw_title(&mut self, width: usize) {
        let mut line = Line::new(self.painter, width);
        line.push(
            &format!("{}{BOLD}", self.painter.fg(self.colors.label)),
            " Skin editor  ",
        );
        line.push(&self.painter.fg(self.colors.text), &self.doc.name);
        if self.doc.is_dirty {
            line.push(&self.painter.fg(self.colors.accent), "  unsaved changes");
        }
        self.screen.put_line(0, 0, line);
    }

    fn describe_help(&self) -> (String, crate::color::Rgb) {
        if self.state.leave_prompt.is_some() {
            return (describe_leave_prompt(self.doc), self.colors.accent);
        }
        if let Some(message) = &self.state.message {
            return (message.clone(), self.colors.accent);
        }
        if let Some(picked) = self.state.new_layer_type {
            let kinds = super::layers::list_layer_types();
            let kind = kinds.get(picked).copied().unwrap_or("");
            return (format!("New layer type  < {kind} >"), self.colors.label);
        }
        let help = find_selected_row(self.state, self.doc)
            .and_then(|row| row.find_field())
            .map_or("", |field| field.help);
        (help.to_string(), self.colors.dim)
    }

    fn draw_help(&mut self, top: usize, width: usize) {
        let (help, color) = self.describe_help();
        for (offset, part) in text::wrap(&self.painter.plain(&help), width, 2)
            .into_iter()
            .enumerate()
        {
            let mut line = Line::new(self.painter, width);
            line.push(&self.painter.fg(color), &part);
            self.screen.put_line(0, top + offset, line);
        }
    }

    fn draw_claude_line(&mut self, top: usize, width: usize) {
        let is_selected = self.state.pane == Pane::Footer;
        let color = match is_selected {
            true => self.colors.label,
            false => self.colors.dim,
        };
        let mut line = Line::new(self.painter, width);
        line.push(&self.painter.fg(color), &self.pointer(is_selected));
        line.push(&self.painter.fg(color), CLAUDE_LINE);
        self.screen.put_line(0, top, line);
    }

    fn describe_hints(&self) -> &'static str {
        if self.state.leave_prompt.is_some() {
            return "s save   d discard   Esc keep editing";
        }
        if self.state.import_path.is_some() {
            return "Type the PNG path   Tab complete   Enter import   Esc cancel";
        }
        if self.state.input.is_some() {
            return "Type the value   Enter set   Esc cancel";
        }
        if self.state.new_layer_type.is_some() {
            return "Left/Right type   Enter add   Esc cancel";
        }
        let is_layer_list = self.state.section == SCENE_SECTION && self.state.open_layer.is_none();
        match is_layer_list {
            true => {
                "Ctrl+S save   Esc close   Enter open   n add   c copy   Del remove   Alt+Up/Down order   Tab pane"
            }
            false => {
                "Ctrl+S save   Esc close   Enter edit   Space toggle   Left/Right step   Tab pane   p preview"
            }
        }
    }

    fn draw_hints(&mut self, top: usize, width: usize) {
        let mut line = Line::new(self.painter, width);
        line.push(&self.painter.fg(self.colors.dim), self.describe_hints());
        self.screen.put_line(0, top, line);
    }
}

pub fn is_editor_too_small(size: (usize, usize)) -> bool {
    is_too_small(size) || size.0 < 100 || size.1 < 24
}

fn build_too_small_rows(
    doc: &EditorDoc,
    colors: &Colors,
    painter: &Painter,
    size: (usize, usize),
) -> Vec<String> {
    let mut rows = place_too_small_message(painter, colors, size.0, "skin editor").rows;
    if !doc.is_dirty {
        return rows;
    }
    let warning = "Unsaved changes. Make the window bigger to save or discard them.";
    for part in text::wrap(warning, size.0, 3) {
        let mut line = Line::new(painter, size.0);
        line.push(&painter.fg(colors.accent), &part);
        rows.push(line.finish());
    }
    rows
}

pub fn render_editor(
    state: &EditorState,
    doc: &EditorDoc,
    size: (u16, u16),
    colors: &Colors,
    painter: &Painter,
) -> Vec<String> {
    let size = (usize::from(size.0), usize::from(size.1));
    if is_editor_too_small(size) {
        return build_too_small_rows(doc, colors, painter, size);
    }
    let layout = build_layout(state, size);
    let mut drawing = Drawing {
        state,
        doc,
        colors,
        painter,
        screen: Screen::new(size.0, size.1),
    };
    drawing.draw_title(size.0);
    drawing.draw_sections(layout.sections);
    if let Some(fields) = layout.fields {
        drawing.draw_fields(fields);
    }
    if let Some(preview) = layout.preview {
        drawing.draw_preview(preview);
    }
    drawing.draw_help(size.1 - HINT_ROWS, size.0);
    drawing.draw_claude_line(size.1 - 2, size.0);
    drawing.draw_hints(size.1 - 1, size.0);
    drawing.screen.into_lines()
}
