use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use super::{Feature, Support, all_features};
use crate::color::Rgb;
use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::skin::{Colors, Skin};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Caps, ColorMode, Mark, Painter, Source};
use crate::text;

const SUBJECT: &str = "status menu";

pub struct StatusInput<'a> {
    pub caps: &'a Caps,
    pub features: &'a [Box<dyn Feature>],
    pub launcher_dir: &'a Path,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusState {
    pub scroll: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusStep {
    Stay,
    Redraw,
    Close,
    OpenSettings,
    OpenWhatsNew,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusExit {
    Closed,
    OpenSettings,
    OpenWhatsNew,
}

fn describe_source(source: Source) -> &'static str {
    match source {
        Source::Detected => "detected",
        Source::Env(name) => name,
    }
}

fn describe_colors(mode: ColorMode) -> &'static str {
    match mode {
        ColorMode::TrueColor => "truecolor",
        ColorMode::Palette256 => "256",
        ColorMode::Palette16 => "16",
    }
}

fn describe_yes_no(value: bool) -> &'static str {
    match value {
        true => "yes",
        false => "no",
    }
}

struct MenuBuilder<'a> {
    input: &'a StatusInput<'a>,
    size: (usize, usize),
    rows: Rows<'a>,
}

impl<'a> MenuBuilder<'a> {
    fn new(input: &'a StatusInput<'a>, size: (usize, usize)) -> MenuBuilder<'a> {
        MenuBuilder {
            input,
            size,
            rows: Rows::new(input.painter, input.colors, size.0),
        }
    }

    fn width(&self) -> usize {
        self.rows.width
    }

    fn style(&self, color: Rgb) -> String {
        self.rows.style(color)
    }

    fn push_fact(&mut self, label: &str, value: &str) {
        let mut line = self.rows.start_line();
        line.push(
            &self.style(self.input.colors.dim),
            &format!("  {label:<10}"),
        );
        line.push(&self.style(self.input.colors.text), value);
        self.rows.push_line(line);
    }

    fn push_platform(&mut self) {
        let caps = self.input.caps;
        self.rows.push_heading("Platform");
        self.push_fact("OS", &format!("{} (detected)", caps.os));
        self.push_fact("Terminal", &format!("{} (detected)", caps.terminal));
        let size = format!("{}x{} (detected)", self.size.0, self.size.1);
        self.push_fact("Size", &size);
        let colors = format!(
            "{} ({})",
            describe_colors(caps.colors),
            describe_source(caps.colors_from)
        );
        self.push_fact("Colors", &colors);
        let unicode = format!(
            "{} ({})",
            describe_yes_no(caps.unicode),
            describe_source(caps.unicode_from)
        );
        self.push_fact("Unicode", &unicode);
        let mouse = format!("{} (detected)", describe_yes_no(caps.mouse));
        self.push_fact("Mouse", &mouse);
    }

    fn push_features(&mut self) {
        self.rows.push_heading("Features");
        let name_width = self
            .input
            .features
            .iter()
            .map(|feature| text::width(feature.name()))
            .max()
            .unwrap_or(0);
        for feature in self.input.features {
            let support = feature.support(self.input.caps, self.size);
            self.push_feature(feature.name(), name_width, &support);
            self.push_notes(&feature.notes());
        }
    }

    fn push_notes(&mut self, notes: &[String]) {
        for note in notes {
            self.rows
                .push_text(self.input.colors.dim, &format!("      {note}"));
        }
    }

    fn push_feature(&mut self, name: &str, name_width: usize, support: &Support) {
        let (mark, color, label) = self.describe_support(support);
        let padded = format!("{name:<name_width$}");
        let one_line = format!("  {mark} {padded}  {label}");
        let mut line = self.rows.start_line();
        line.push(&self.style(color), &format!("  {mark} "));
        if text::width(&one_line) <= self.width() {
            line.push(&self.style(self.input.colors.text), &padded);
            line.push(&self.style(color), &format!("  {label}"));
            self.rows.push_line(line);
            return;
        }
        line.push(&self.style(self.input.colors.text), name);
        self.rows.push_line(line);
        self.rows.push_wrapped(color, "      ", &label);
    }

    fn describe_support(&self, support: &Support) -> (String, Rgb, String) {
        let colors = self.input.colors;
        let painter = self.input.painter;
        match support {
            Support::Full => (painter.glyph(Mark::Ok), colors.label, "Full".to_string()),
            Support::Fallback(reason) => (
                "~".to_string(),
                colors.age[1],
                format!("Fallback: {reason}"),
            ),
            Support::Unavailable(reason) => (
                painter.glyph(Mark::Fail),
                colors.accent,
                format!("Unavailable: {reason}"),
            ),
        }
    }

    fn push_about(&mut self) {
        self.rows.push_heading("About");
        self.push_fact("Version", env!("CARGO_PKG_VERSION"));
        let settings_file = self.input.launcher_dir.join("settings.toml");
        self.push_path("Settings file", &settings_file);
        self.push_path("Skins folder", &self.input.launcher_dir.join("skins"));
    }

    fn push_path(&mut self, label: &str, path: &Path) {
        self.push_fact(label, "");
        let shown =
            text::keep_path_end(&path.display().to_string(), self.width().saturating_sub(4));
        self.rows
            .push_text(self.input.colors.dim, &format!("    {shown}"));
    }

    fn build(mut self) -> Rows<'a> {
        self.push_platform();
        self.rows.push_blank();
        self.push_features();
        self.rows.push_blank();
        self.push_about();
        self.rows.push_blank();
        self.rows
            .push_text(self.input.colors.dim, "Ctrl+O opens settings");
        self.rows
            .push_text(self.input.colors.dim, "Ctrl+N shows what's new");
        self.rows
    }
}

#[cfg(test)]
fn status_lines(input: &StatusInput, size: (usize, usize)) -> Vec<String> {
    if is_too_small(size) {
        return place_too_small_message(input.painter, input.colors, size.0, SUBJECT).rows;
    }
    MenuBuilder::new(input, size).build().into_lines()
}

pub fn list_status_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Read",
            vec![
                ActionItem::on_bar("Up/Down", "scroll"),
                ActionItem::on_bar("Esc", "close"),
                ActionItem::new("wheel", "scroll"),
                ActionItem::new("F1", "close"),
            ],
        ),
        ActionGroup::new(
            "Go to",
            vec![
                ActionItem::new("ctrl+o", "settings"),
                ActionItem::new("ctrl+n", "what's new"),
                ActionItem::new("ctrl+c", "close"),
                ActionItem::on_bar("ctrl+k", "actions"),
            ],
        ),
    ]
}

pub fn place_status_box(input: &StatusInput, size: (usize, usize), scroll: usize) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(input.painter, input.colors, size.0, SUBJECT);
    }
    let rows = MenuBuilder::new(input, size).build();
    let bar = describe_bar(&list_bar_items(&list_status_actions()));
    let footer = Footer {
        text: &bar,
        color: input.colors.dim,
    };
    place_box(
        input.painter,
        input.colors,
        size,
        " Status ",
        &rows,
        Window::Offset(scroll),
        &footer,
    )
}

fn handle_control_key(code: KeyCode) -> StatusStep {
    match code {
        KeyCode::Char('c') => StatusStep::Close,
        KeyCode::Char('o') => StatusStep::OpenSettings,
        KeyCode::Char('n') => StatusStep::OpenWhatsNew,
        _ => StatusStep::Stay,
    }
}

fn scroll_by(state: &mut StatusState, step: isize) -> StatusStep {
    state.scroll = state.scroll.saturating_add_signed(step);
    StatusStep::Redraw
}

pub fn handle_status_key(state: &mut StatusState, key: KeyEvent) -> StatusStep {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return handle_control_key(key.code);
    }
    match key.code {
        KeyCode::Esc | KeyCode::F(1) => StatusStep::Close,
        KeyCode::Up => scroll_by(state, -1),
        KeyCode::Down => scroll_by(state, 1),
        _ => StatusStep::Stay,
    }
}

pub fn run_status(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    launcher_dir: &Path,
) -> StatusExit {
    let features = all_features();
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let caps = session.caps.clone();
    let opened_size = session.size();
    let input = StatusInput {
        caps: &caps,
        features: &features,
        launcher_dir,
        colors: &skin.colors,
        painter: &painter,
    };
    let mut state = StatusState::default();
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    loop {
        if session.size() != opened_size {
            return StatusExit::Closed;
        }
        if needs_draw {
            let placed = place_status_box(&input, opened_size, state.scroll);
            state.scroll = placed.start;
            draw_over_backdrop(session, backdrop, &placed);
            let groups = list_status_actions();
            draw_actions_box(
                session,
                &actions,
                &groups,
                opened_size,
                input.colors,
                input.painter,
            );
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_status_actions();
        if let Some(actions_step) = actions.take_input(&received, &groups, opened_size.1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => handle_status_key(&mut state, key),
            Input::Wheel(step) => scroll_by(&mut state, isize::from(step)),
            Input::Resize(..) => StatusStep::Close,
            Input::Click { .. } => StatusStep::Stay,
        };
        match step {
            StatusStep::Stay => {}
            StatusStep::Redraw => needs_draw = true,
            StatusStep::Close => return StatusExit::Closed,
            StatusStep::OpenSettings => return StatusExit::OpenSettings,
            StatusStep::OpenWhatsNew => return StatusExit::OpenWhatsNew,
        }
    }
}

#[cfg(test)]
mod tests;
