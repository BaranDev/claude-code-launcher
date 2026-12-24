use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::SettingsResult;
use super::SettingsState;
use super::SettingsStep;
use super::setup_rows::SetupModel;
use super::skin_chat::start_skin_chat_prompt;
use crate::features::panel::{Rows, StatusContext};
use crate::features::skin_editor::run::run_skin_editor;
use crate::features::skin_editor::start::{StartingPoint, open_doc};
use crate::features::skin_editor::state::EditorExit;
use crate::skin::{Colors, Skin, check_new_skin_name, label_skin, list_builtin_skins};
use crate::term::session::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewSkinFlow {
    Start(usize),
    Name { start: StartingPoint, typed: String },
}

fn capitalize(name: &str) -> String {
    let mut glyphs = name.chars();
    match glyphs.next() {
        Some(first) => first.to_uppercase().chain(glyphs).collect(),
        None => String::new(),
    }
}

fn list_start_choices() -> Vec<(String, StartingPoint)> {
    let builtins = list_builtin_skins().iter().map(|(name, _)| {
        (
            capitalize(label_skin(name)),
            StartingPoint::Builtin((*name).to_string()),
        )
    });
    std::iter::once(("Copy current".to_string(), StartingPoint::CopyActive))
        .chain(builtins)
        .chain(std::iter::once(("Blank".to_string(), StartingPoint::Blank)))
        .collect()
}

pub fn start_new_skin(state: &mut SettingsState) -> SettingsStep {
    state.new_skin = Some(NewSkinFlow::Start(0));
    state.message = None;
    SettingsStep::Redraw
}

pub fn point_at_start(state: &mut SettingsState, clicked: Option<usize>) -> bool {
    let clicked = clicked.filter(|index| *index < list_start_choices().len());
    let (Some(NewSkinFlow::Start(at)), Some(index)) = (&mut state.new_skin, clicked) else {
        return false;
    };
    *at = index;
    true
}

fn move_start_choice(state: &mut SettingsState, at: usize, step: isize) -> SettingsStep {
    let count = list_start_choices().len() as isize;
    let next = (at as isize + step).rem_euclid(count) as usize;
    state.new_skin = Some(NewSkinFlow::Start(next));
    SettingsStep::Redraw
}

fn handle_start_key(state: &mut SettingsState, at: usize, key: KeyEvent) -> SettingsStep {
    match key.code {
        KeyCode::Up => move_start_choice(state, at, -1),
        KeyCode::Down => move_start_choice(state, at, 1),
        KeyCode::Enter => {
            let start = list_start_choices()[at].1.clone();
            state.new_skin = Some(NewSkinFlow::Name {
                start,
                typed: String::new(),
            });
            state.message = None;
            SettingsStep::Redraw
        }
        KeyCode::Esc => {
            state.new_skin = None;
            state.message = None;
            SettingsStep::Redraw
        }
        _ => SettingsStep::Stay,
    }
}

fn go_back_to_start(state: &mut SettingsState, start: &StartingPoint) -> SettingsStep {
    let at = list_start_choices()
        .iter()
        .position(|(_, choice)| choice == start)
        .unwrap_or(0);
    state.new_skin = Some(NewSkinFlow::Start(at));
    state.message = None;
    SettingsStep::Redraw
}

fn edit_name(state: &mut SettingsState, start: StartingPoint, typed: String) -> SettingsStep {
    state.new_skin = Some(NewSkinFlow::Name { start, typed });
    state.message = None;
    SettingsStep::Redraw
}

fn submit_name(state: &mut SettingsState, launcher_dir: &Path, typed: &str) -> SettingsStep {
    match check_new_skin_name(typed, launcher_dir) {
        Ok(()) => SettingsStep::OpenEditor,
        Err(message) => {
            state.message = Some(message);
            SettingsStep::Redraw
        }
    }
}

fn handle_name_key(
    state: &mut SettingsState,
    launcher_dir: &Path,
    flow: (StartingPoint, String),
    key: KeyEvent,
) -> SettingsStep {
    let (start, mut typed) = flow;
    match key.code {
        KeyCode::Enter => submit_name(state, launcher_dir, &typed),
        KeyCode::Esc => go_back_to_start(state, &start),
        KeyCode::Backspace => {
            typed.pop();
            edit_name(state, start, typed)
        }
        KeyCode::Char(glyph) => {
            typed.push(glyph);
            edit_name(state, start, typed)
        }
        _ => SettingsStep::Stay,
    }
}

pub fn handle_new_skin_key(
    state: &mut SettingsState,
    launcher_dir: &Path,
    key: KeyEvent,
) -> Option<SettingsStep> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return None;
    }
    let step = match state.new_skin.clone()? {
        NewSkinFlow::Start(at) => handle_start_key(state, at, key),
        NewSkinFlow::Name { start, typed } => {
            handle_name_key(state, launcher_dir, (start, typed), key)
        }
    };
    Some(step)
}

pub fn take_editor_request(state: &mut SettingsState) -> Option<(StartingPoint, String)> {
    let Some(NewSkinFlow::Name { start, typed }) = state.new_skin.take() else {
        return None;
    };
    state.message = None;
    Some((start, typed))
}

fn describe_use_prompt(name: &str) -> String {
    format!("Use {name} now? Enter is yes, Esc is no.")
}

impl SettingsState {
    pub fn is_asking_use_skin(&self) -> bool {
        let Some(name) = &self.use_prompt else {
            return false;
        };
        self.message.as_deref() == Some(describe_use_prompt(name).as_str())
    }

    pub fn drop_use_prompt(&mut self) {
        if self.is_asking_use_skin() {
            self.message = None;
        }
        self.use_prompt = None;
    }
}

pub fn answer_use_prompt(state: &mut SettingsState, key: KeyEvent) -> Option<SettingsStep> {
    if !state.is_asking_use_skin() {
        return None;
    }
    match key.code {
        KeyCode::Enter => Some(SettingsStep::UseNewSkin),
        KeyCode::Esc => {
            state.drop_use_prompt();
            Some(SettingsStep::Redraw)
        }
        _ => {
            state.drop_use_prompt();
            None
        }
    }
}

pub fn take_used_skin(state: &mut SettingsState) -> Option<String> {
    state.message = None;
    state.use_prompt.take()
}

pub fn finish_use_skin(state: &mut SettingsState) -> SettingsResult {
    match take_used_skin(state) {
        Some(name) => SettingsResult::SwitchSkin(name),
        None => SettingsResult::Closed,
    }
}

pub fn push_skin_chat_row(rows: &mut Rows, colors: &Colors, is_selected: bool) {
    let mut line = rows.start_choice(is_selected);
    line.push(&rows.style(colors.label), "Have Claude make a skin for you");
    rows.push_line(line);
}

pub fn finish_editor(state: &mut SettingsState, model: &SetupModel, exit: EditorExit) {
    match exit {
        EditorExit::Closed => state.message = None,
        EditorExit::Saved(name) => {
            state.message = Some(describe_use_prompt(&name));
            state.use_prompt = Some(name);
        }
        EditorExit::AskClaude | EditorExit::SavedAskClaude(_) => {
            start_skin_chat_prompt(state, model);
        }
    }
}

pub fn run_new_skin_editor(
    session: &mut Session,
    state: &mut SettingsState,
    model: &SetupModel,
    editing: (&StatusContext, &Skin),
) {
    let (context, skin) = editing;
    let Some((start, name)) = take_editor_request(state) else {
        return;
    };
    let opened = open_doc(start, &name, context.launcher_dir, context.active_skin);
    let doc = match opened {
        Ok(doc) => doc,
        Err(message) => {
            state.message = Some(message);
            return;
        }
    };
    let exit = run_skin_editor(session, doc, context.launcher_dir, skin);
    session.clear();
    finish_editor(state, model, exit);
}

pub fn push_create_row(rows: &mut Rows, colors: &Colors, is_selected: bool) {
    let mut line = rows.start_choice(is_selected);
    line.push(&rows.style(colors.label), "Make a new skin");
    rows.push_line(line);
}

pub fn find_flow_keys(flow: &NewSkinFlow) -> &'static str {
    match flow {
        NewSkinFlow::Start(_) => "Up/Down move   Enter choose   Esc cancel",
        NewSkinFlow::Name { .. } => "Enter open the editor   Esc back",
    }
}

pub fn push_new_skin_rows(rows: &mut Rows, colors: &Colors, flow: &NewSkinFlow) {
    match flow {
        NewSkinFlow::Start(at) => push_start_rows(rows, colors, *at),
        NewSkinFlow::Name { typed, .. } => {
            rows.mark_focus();
            rows.push_text(colors.text, &format!("    Its name  {typed}_"));
        }
    }
}

fn push_start_rows(rows: &mut Rows, colors: &Colors, selected: usize) {
    rows.push_text(colors.dim, "    Start from");
    for (index, (label, _)) in list_start_choices().iter().enumerate() {
        let mut line = rows.start_choice(index == selected);
        line.push(&rows.style(colors.text), &format!("  {label}"));
        rows.push_line(line);
    }
}
