use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Feature, Support, all_features};
use crate::color::Rgb;
use crate::settings::Settings;
use crate::skin::{Colors, Skin, SkinEntry, SkinIssue, builtin_skin};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{BOLD, Caps, ColorMode, Painter, RESET, Source};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};

const BUILTIN_SKIN: &str = "synthwave";

pub struct StatusInput<'a> {
    pub caps: &'a Caps,
    pub features: &'a [Box<dyn Feature>],
    pub skins: &'a [SkinEntry],
    pub settings: &'a Settings,
    pub launcher_dir: &'a Path,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
}

pub struct StatusContext<'a> {
    pub launcher_dir: &'a Path,
    pub active_skin: &'a str,
    pub skin_issues: &'a [SkinIssue],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusResult {
    pub skin_changed: Option<String>,
    pub animations: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuState {
    pub selected: usize,
    pub animations: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusStep {
    Stay,
    Redraw,
    Close,
    Apply(usize),
}

pub struct PlacedBox {
    pub rows: Vec<String>,
    pub left: usize,
    pub top: usize,
}

struct Menu {
    lines: Vec<String>,
    selected_line: usize,
}

pub fn list_known_skins(active_name: &str, skin: &Skin, issues: &[SkinIssue]) -> Vec<SkinEntry> {
    let builtin = builtin_skin();
    let builtin_entry = SkinEntry {
        name: BUILTIN_SKIN.to_string(),
        author: builtin.author.clone(),
        builtin: true,
        issues: Vec::new(),
    };
    if active_name == BUILTIN_SKIN {
        return vec![SkinEntry {
            issues: issues.to_vec(),
            ..builtin_entry
        }];
    }
    let author = match *skin == builtin {
        true => String::new(),
        false => skin.author.clone(),
    };
    let active_entry = SkinEntry {
        name: active_name.to_string(),
        author,
        builtin: false,
        issues: issues.to_vec(),
    };
    vec![builtin_entry, active_entry]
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

fn keep_path_end(path: &str, cells: usize) -> String {
    if text::width(path) <= cells {
        return path.to_string();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut used = 1;
    for glyph in path.chars().rev() {
        used += text::char_width(glyph);
        if used > cells {
            break;
        }
        kept.push(glyph);
    }
    kept.push('…');
    kept.iter().rev().collect()
}

struct MenuBuilder<'a> {
    input: &'a StatusInput<'a>,
    size: (usize, usize),
    width: usize,
    selected: usize,
    lines: Vec<String>,
    selected_line: usize,
}

impl<'a> MenuBuilder<'a> {
    fn new(input: &'a StatusInput<'a>, size: (usize, usize), selected: usize) -> MenuBuilder<'a> {
        MenuBuilder {
            input,
            size,
            width: box_width(size.0).saturating_sub(4),
            selected: selected.min(input.skins.len()),
            lines: Vec::new(),
            selected_line: 0,
        }
    }

    fn start_line(&self) -> Line<'a> {
        Line::new(self.input.painter, self.width)
    }

    fn style(&self, color: Rgb) -> String {
        self.input.painter.fg(color)
    }

    fn push_line(&mut self, line: Line) {
        self.lines.push(line.finish());
    }

    fn push_blank(&mut self) {
        let line = self.start_line();
        self.push_line(line);
    }

    fn push_heading(&mut self, title: &str) {
        let mut line = self.start_line();
        let style = format!("{}{BOLD}", self.style(self.input.colors.label));
        line.push(&style, title);
        self.push_line(line);
    }

    fn push_fact(&mut self, label: &str, value: &str) {
        let mut line = self.start_line();
        line.push(
            &self.style(self.input.colors.dim),
            &format!("  {label:<10}"),
        );
        line.push(&self.style(self.input.colors.text), value);
        self.push_line(line);
    }

    fn push_platform(&mut self) {
        let caps = self.input.caps;
        self.push_heading("Platform");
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
        self.push_heading("Features");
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
        }
    }

    fn push_feature(&mut self, name: &str, name_width: usize, support: &Support) {
        let (mark, color, label) = self.describe_support(support);
        let padded = format!("{name:<name_width$}");
        let one_line = format!("  {mark} {padded}  {label}");
        let mut line = self.start_line();
        line.push(&self.style(color), &format!("  {mark} "));
        if text::width(&one_line) <= self.width {
            line.push(&self.style(self.input.colors.text), &padded);
            line.push(&self.style(color), &format!("  {label}"));
            self.push_line(line);
            return;
        }
        line.push(&self.style(self.input.colors.text), name);
        self.push_line(line);
        for part in text::wrap(&label, self.width.saturating_sub(6), 2) {
            let mut detail = self.start_line();
            detail.push(&self.style(color), &format!("      {part}"));
            self.push_line(detail);
        }
    }

    fn describe_support(&self, support: &Support) -> (&'static str, Rgb, String) {
        let colors = self.input.colors;
        match support {
            Support::Full => ("✓", colors.label, "Full".to_string()),
            Support::Fallback(reason) => ("~", colors.age[1], format!("Fallback: {reason}")),
            Support::Unavailable(reason) => ("✗", colors.accent, format!("Unavailable: {reason}")),
        }
    }

    fn start_choice_line(&mut self, index: usize) -> Line<'a> {
        let colors = self.input.colors;
        let mut line = self.start_line();
        let is_selected = index == self.selected;
        if is_selected {
            self.selected_line = self.lines.len();
            line = line.on_background(colors.highlight_bg);
        }
        let pointer = match is_selected {
            true => "▸ ",
            false => "  ",
        };
        line.push(&self.style(colors.pointer), &format!("  {pointer}"));
        line
    }

    fn push_skins(&mut self) {
        self.push_heading("Skins");
        if self.input.skins.is_empty() {
            let mut line = self.start_line();
            line.push(&self.style(self.input.colors.dim), "  no skins found");
            self.push_line(line);
        }
        for (index, entry) in self.input.skins.iter().enumerate() {
            self.push_skin(index, entry);
        }
    }

    fn push_skin(&mut self, index: usize, entry: &SkinEntry) {
        let colors = self.input.colors;
        let mut line = self.start_choice_line(index);
        line.push(&self.style(colors.text), &entry.name);
        if !entry.author.is_empty() {
            line.push(&self.style(colors.dim), &format!("  by {}", entry.author));
        }
        if entry.builtin {
            line.push(&self.style(colors.dim), "  built-in");
        }
        if entry.name == self.input.settings.skin {
            line.push(&self.style(colors.label), "  active");
        }
        self.push_line(line);
        let Some(issue) = entry.issues.first() else {
            return;
        };
        let reason = describe_issue(issue);
        for part in text::wrap(&reason, self.width.saturating_sub(6), 2) {
            let mut detail = self.start_line();
            detail.push(&self.style(colors.accent), &format!("    ✗ {part}"));
            self.push_line(detail);
        }
    }

    fn push_settings(&mut self) {
        let colors = self.input.colors;
        self.push_heading("Settings");
        let mut line = self.start_choice_line(self.input.skins.len());
        line.push(&self.style(colors.text), "Animations  ");
        let state = match self.input.settings.animations {
            true => "on",
            false => "off",
        };
        line.push(&format!("{}{BOLD}", self.style(colors.label)), state);
        line.push(&self.style(colors.dim), "  (Ctrl+A)");
        self.push_line(line);
        self.push_fact("Version", env!("CARGO_PKG_VERSION"));
        let settings_file = self.input.launcher_dir.join("settings.toml");
        self.push_path("Settings file", &settings_file);
        self.push_path("Skins folder", &self.input.launcher_dir.join("skins"));
    }

    fn push_path(&mut self, label: &str, path: &Path) {
        self.push_fact(label, "");
        let mut line = self.start_line();
        let shown = keep_path_end(&path.display().to_string(), self.width.saturating_sub(4));
        line.push(&self.style(self.input.colors.dim), &format!("    {shown}"));
        self.push_line(line);
    }

    fn build(mut self) -> Menu {
        self.push_platform();
        self.push_blank();
        self.push_features();
        self.push_blank();
        self.push_skins();
        self.push_blank();
        self.push_settings();
        Menu {
            lines: self.lines,
            selected_line: self.selected_line,
        }
    }
}

fn describe_issue(issue: &SkinIssue) -> String {
    match issue.path.is_empty() {
        true => issue.message.clone(),
        false => format!("{}: {}", issue.path, issue.message),
    }
}

fn box_width(columns: usize) -> usize {
    columns.min(72)
}

fn is_too_small(size: (usize, usize)) -> bool {
    size.0 < 40 || size.1 < 8
}

fn build_too_small_line(input: &StatusInput, columns: usize) -> String {
    let mut line = Line::new(input.painter, columns);
    line.push(
        &input.painter.fg(input.colors.dim),
        "terminal too small for the status menu",
    );
    line.finish()
}

pub fn status_lines(input: &StatusInput, size: (usize, usize), selected: usize) -> Vec<String> {
    if is_too_small(size) {
        return vec![build_too_small_line(input, size.0)];
    }
    MenuBuilder::new(input, size, selected).build().lines
}

fn find_window_start(selected_line: usize, window: usize, total: usize) -> usize {
    if total <= window {
        return 0;
    }
    (selected_line + 1)
        .saturating_sub(window)
        .min(total - window)
}

fn build_hint_line<'a>(input: &StatusInput<'a>, width: usize) -> Line<'a> {
    let mut line = Line::new(input.painter, width);
    line.push(
        &input.painter.fg(input.colors.dim),
        "Up/Down move   Enter apply   Esc close",
    );
    line
}

pub fn place_status_box(input: &StatusInput, size: (usize, usize), selected: usize) -> PlacedBox {
    if is_too_small(size) {
        return PlacedBox {
            rows: vec![build_too_small_line(input, size.0)],
            left: 0,
            top: 0,
        };
    }
    let menu = MenuBuilder::new(input, size, selected).build();
    let box_w = box_width(size.0);
    let box_h = size.1.min(menu.lines.len() + 3);
    let window = box_h - 3;
    let start = find_window_start(menu.selected_line, window, menu.lines.len());
    let mut screen = Screen::new(box_w, box_h);
    let rect = Rect {
        x: 0,
        y: 0,
        w: box_w,
        h: box_h,
    };
    let style = BoxStyle {
        border: input.colors.border_details,
        label: " Status ",
        label_color: input.colors.label,
    };
    screen.draw_box(input.painter, rect, &style);
    for (offset, row) in menu.lines.iter().skip(start).take(window).enumerate() {
        screen.put(2, 1 + offset, box_w - 4, row.clone());
    }
    screen.put_line(2, box_h - 2, build_hint_line(input, box_w - 4));
    PlacedBox {
        rows: screen.into_lines(),
        left: (size.0 - box_w) / 2,
        top: (size.1 - box_h) / 2,
    }
}

fn is_control_key(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
}

fn handle_control_key(state: &mut MenuState, code: KeyCode) -> StatusStep {
    match code {
        KeyCode::Char('c' | 'o') => StatusStep::Close,
        KeyCode::Char('a') => flip_animations(state),
        _ => StatusStep::Stay,
    }
}

fn flip_animations(state: &mut MenuState) -> StatusStep {
    state.animations = !state.animations;
    StatusStep::Redraw
}

fn move_selection(state: &mut MenuState, step: isize, skin_count: usize) -> StatusStep {
    let count = (skin_count + 1) as isize;
    state.selected = (state.selected as isize + step).rem_euclid(count) as usize;
    StatusStep::Redraw
}

fn choose_row(state: &mut MenuState, skin_count: usize) -> StatusStep {
    if state.selected < skin_count {
        return StatusStep::Apply(state.selected);
    }
    flip_animations(state)
}

pub fn handle_status_key(state: &mut MenuState, key: KeyEvent, skin_count: usize) -> StatusStep {
    if is_control_key(&key) {
        return handle_control_key(state, key.code);
    }
    match key.code {
        KeyCode::Esc | KeyCode::F(1) => StatusStep::Close,
        KeyCode::Up => move_selection(state, -1, skin_count),
        KeyCode::Down => move_selection(state, 1, skin_count),
        KeyCode::Enter => choose_row(state, skin_count),
        _ => StatusStep::Stay,
    }
}

fn dim_rows(rows: &[String]) -> Vec<String> {
    let resume = format!("{RESET}\x1b[2m");
    rows.iter()
        .map(|row| format!("\x1b[2m{}{RESET}", row.replace(RESET, &resume)))
        .collect()
}

fn draw_status(session: &mut Session, backdrop: &[String], input: &StatusInput, state: &MenuState) {
    session.draw_rows(&dim_rows(backdrop), 0);
    let placed = place_status_box(input, session.size(), state.selected);
    session.draw_block(&placed.rows, placed.left, placed.top);
}

fn finish(state: &MenuState, skin_changed: Option<String>) -> StatusResult {
    StatusResult {
        skin_changed,
        animations: state.animations,
    }
}

pub fn run_status(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    context: &StatusContext,
    animations: bool,
) -> StatusResult {
    let features = all_features();
    let skins = list_known_skins(context.active_skin, skin, context.skin_issues);
    let painter = Painter::new(session.caps.colors, session.caps.unicode);
    let caps = session.caps.clone();
    let opened_size = session.size();
    let mut state = MenuState {
        selected: 0,
        animations,
    };
    let mut needs_draw = true;
    loop {
        if session.size() != opened_size {
            return finish(&state, None);
        }
        let settings = Settings {
            skin: context.active_skin.to_string(),
            animations: state.animations,
        };
        let input = StatusInput {
            caps: &caps,
            features: &features,
            skins: &skins,
            settings: &settings,
            launcher_dir: context.launcher_dir,
            colors: &skin.colors,
            painter: &painter,
        };
        if needs_draw {
            draw_status(session, backdrop, &input, &state);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let step = match received {
            Input::Key(key) => handle_status_key(&mut state, key, skins.len()),
            Input::Wheel(step) => move_selection(&mut state, isize::from(step), skins.len()),
            Input::Resize(..) => StatusStep::Close,
            Input::Click { .. } => StatusStep::Stay,
        };
        match step {
            StatusStep::Stay => {}
            StatusStep::Redraw => needs_draw = true,
            StatusStep::Close => return finish(&state, None),
            StatusStep::Apply(index) => {
                return finish(&state, pick_new_skin(&skins, index, context));
            }
        }
    }
}

fn pick_new_skin(skins: &[SkinEntry], index: usize, context: &StatusContext) -> Option<String> {
    let entry = skins.get(index)?;
    (entry.name != context.active_skin).then(|| entry.name.clone())
}

#[cfg(test)]
mod tests;
