use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use super::status::StatusContext;
use crate::color::Rgb;
use crate::settings::switches::{SWITCHES, flip_animations};
use crate::settings::{Settings, describe_save_failure};
use crate::skin::{Colors, Skin, SkinEntry, list_skins};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::text;
use crate::ui::Line;

const SUBJECT: &str = "settings panel";

pub struct SettingsInput<'a> {
    pub skins: &'a [SkinEntry],
    pub settings: &'a Settings,
    pub active_skin: &'a str,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
    pub message: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsState {
    pub selected: usize,
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsStep {
    Stay,
    Redraw,
    Close,
    Apply(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsResult {
    pub skin_changed: Option<String>,
}

fn list_menu_skins(context: &StatusContext) -> Vec<SkinEntry> {
    let mut skins = list_skins(context.launcher_dir);
    if skins.iter().any(|entry| entry.name == context.active_skin) {
        return skins;
    }
    skins.push(SkinEntry {
        name: context.active_skin.to_string(),
        author: String::new(),
        builtin: false,
        issues: context.skin_issues.to_vec(),
    });
    skins
}

fn pick_new_skin(skins: &[SkinEntry], index: usize, active_skin: &str) -> Option<String> {
    let entry = skins.get(index)?;
    (entry.name != active_skin).then(|| entry.name.clone())
}

struct PanelBuilder<'a> {
    input: &'a SettingsInput<'a>,
    selected: usize,
    rows: Rows<'a>,
}

impl<'a> PanelBuilder<'a> {
    fn new(
        input: &'a SettingsInput<'a>,
        size: (usize, usize),
        selected: usize,
    ) -> PanelBuilder<'a> {
        PanelBuilder {
            input,
            selected,
            rows: Rows::new(input.painter, input.colors, size.0),
        }
    }

    fn style(&self, color: Rgb) -> String {
        self.rows.style(color)
    }

    fn start_choice_line(&mut self, index: usize) -> Line<'a> {
        let colors = self.input.colors;
        let mut line = self.rows.start_line();
        let is_selected = index == self.selected;
        if is_selected {
            self.rows.mark_focus();
            line = line.on_background(colors.highlight_bg);
        }
        let pointer = match is_selected {
            true => "▸ ",
            false => "  ",
        };
        line.push(&self.style(colors.pointer), &format!("  {pointer}"));
        line
    }

    fn describe_switch_state(&self, is_on: bool) -> (String, Rgb) {
        let colors = self.input.colors;
        let is_unicode = self.input.painter.is_unicode();
        match (is_on, is_unicode) {
            (true, true) => ("● on".to_string(), colors.label),
            (false, true) => ("○ off".to_string(), colors.dim),
            (true, false) => ("[x] on".to_string(), colors.label),
            (false, false) => ("[ ] off".to_string(), colors.dim),
        }
    }

    fn push_switches(&mut self) {
        let colors = self.input.colors;
        let name_width = SWITCHES
            .iter()
            .map(|switch| text::width(switch.name))
            .max()
            .unwrap_or(0);
        for (index, switch) in SWITCHES.iter().enumerate() {
            let (state, color) = self.describe_switch_state((switch.read)(self.input.settings));
            let mut line = self.start_choice_line(index);
            line.push(
                &self.style(colors.text),
                &format!("{:<name_width$}  ", switch.name),
            );
            line.push(&self.style(color), &state);
            self.rows.push_line(line);
            self.rows
                .push_text(colors.dim, &format!("      {}", switch.hint));
        }
    }

    fn push_skins(&mut self) {
        let colors = self.input.colors;
        self.rows.push_heading("Skins");
        if self.input.skins.is_empty() {
            self.rows.push_text(colors.dim, "  no skins found");
        }
        for (index, entry) in self.input.skins.iter().enumerate() {
            self.push_skin(SWITCHES.len() + index, entry);
        }
    }

    fn push_skin(&mut self, row: usize, entry: &SkinEntry) {
        let colors = self.input.colors;
        let mut line = self.start_choice_line(row);
        line.push(&self.style(colors.text), &entry.name);
        if !entry.author.is_empty() {
            line.push(&self.style(colors.dim), &format!("  by {}", entry.author));
        }
        if entry.builtin {
            line.push(&self.style(colors.dim), "  built-in");
        }
        if entry.overrides_builtin() {
            line.push(&self.style(colors.dim), "  (overrides built-in)");
        }
        if entry.name == self.input.active_skin {
            line.push(&self.style(colors.label), "  active");
        }
        self.rows.push_line(line);
        let Some(issue) = entry.issues.first() else {
            return;
        };
        self.rows
            .push_wrapped(colors.accent, "    ✗ ", &issue.to_string());
    }

    fn build(mut self) -> Rows<'a> {
        self.push_switches();
        self.rows.push_blank();
        self.push_skins();
        self.rows
    }
}

pub fn settings_lines(input: &SettingsInput, size: (usize, usize), selected: usize) -> Vec<String> {
    if is_too_small(size) {
        return place_too_small_message(input.painter, input.colors, size.0, SUBJECT).rows;
    }
    PanelBuilder::new(input, size, selected)
        .build()
        .into_lines()
}

pub fn place_settings_box(
    input: &SettingsInput,
    size: (usize, usize),
    selected: usize,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(input.painter, input.colors, size.0, SUBJECT);
    }
    let rows = PanelBuilder::new(input, size, selected).build();
    let footer = match input.message {
        Some(message) => Footer {
            text: message,
            color: input.colors.accent,
        },
        None => Footer {
            text: "Up/Down move   Enter or Space change   Esc close",
            color: input.colors.dim,
        },
    };
    place_box(
        input.painter,
        input.colors,
        size,
        " Settings ",
        &rows,
        Window::Follow,
        &footer,
    )
}

fn save_after_change(state: &mut SettingsState, settings: &Settings, launcher_dir: &Path) {
    state.message = settings
        .save(launcher_dir)
        .err()
        .map(|error| describe_save_failure(launcher_dir, &error));
}

fn flip_switch(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
    flip: fn(&mut Settings),
) -> SettingsStep {
    flip(settings);
    save_after_change(state, settings, launcher_dir);
    SettingsStep::Redraw
}

fn handle_control_key(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
    code: KeyCode,
) -> SettingsStep {
    match code {
        KeyCode::Char('c' | 'o') => SettingsStep::Close,
        KeyCode::Char('a') => flip_switch(state, settings, launcher_dir, flip_animations),
        _ => SettingsStep::Stay,
    }
}

fn move_selection(state: &mut SettingsState, step: isize, skin_count: usize) -> SettingsStep {
    let count = (SWITCHES.len() + skin_count) as isize;
    state.selected = (state.selected as isize + step).rem_euclid(count) as usize;
    SettingsStep::Redraw
}

fn change_selected_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    let Some(switch) = SWITCHES.get(state.selected) else {
        return SettingsStep::Stay;
    };
    flip_switch(state, settings, launcher_dir, switch.flip)
}

fn choose_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    match state.selected.checked_sub(SWITCHES.len()) {
        Some(skin_index) => SettingsStep::Apply(skin_index),
        None => change_selected_row(state, settings, launcher_dir),
    }
}

pub fn handle_settings_key(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
    key: KeyEvent,
    skin_count: usize,
) -> SettingsStep {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return handle_control_key(state, settings, launcher_dir, key.code);
    }
    match key.code {
        KeyCode::Esc => SettingsStep::Close,
        KeyCode::Up => move_selection(state, -1, skin_count),
        KeyCode::Down => move_selection(state, 1, skin_count),
        KeyCode::Enter => choose_row(state, settings, launcher_dir),
        KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right => {
            change_selected_row(state, settings, launcher_dir)
        }
        _ => SettingsStep::Stay,
    }
}

pub fn run_settings(
    session: &mut Session,
    backdrop: &[String],
    skin: &Skin,
    context: &StatusContext,
    settings: &mut Settings,
) -> SettingsResult {
    let skins = list_menu_skins(context);
    let painter = Painter::new(session.caps.colors, session.caps.unicode);
    let opened_size = session.size();
    let mut state = SettingsState::default();
    let mut needs_draw = true;
    loop {
        if session.size() != opened_size {
            return SettingsResult { skin_changed: None };
        }
        if needs_draw {
            let input = SettingsInput {
                skins: &skins,
                settings,
                active_skin: context.active_skin,
                colors: &skin.colors,
                painter: &painter,
                message: state.message.as_deref(),
            };
            let placed = place_settings_box(&input, opened_size, state.selected);
            draw_over_backdrop(session, backdrop, &placed);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let step = match received {
            Input::Key(key) => {
                handle_settings_key(&mut state, settings, context.launcher_dir, key, skins.len())
            }
            Input::Wheel(step) => move_selection(&mut state, isize::from(step), skins.len()),
            Input::Resize(..) => SettingsStep::Close,
            Input::Click { .. } => SettingsStep::Stay,
        };
        match step {
            SettingsStep::Stay => {}
            SettingsStep::Redraw => needs_draw = true,
            SettingsStep::Close => return SettingsResult { skin_changed: None },
            SettingsStep::Apply(index) => {
                let skin_changed = pick_new_skin(&skins, index, context.active_skin);
                return SettingsResult { skin_changed };
            }
        }
    }
}

#[cfg(test)]
mod tests;
