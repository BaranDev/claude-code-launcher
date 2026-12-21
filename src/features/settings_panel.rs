use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use self::actions_list::list_settings_actions;
use self::change_log::{log_row_change, switch_word};
use self::setup_rows::{Direction, SetupModel, SetupRow};
use self::setup_view::{SetupSource, push_setup_rows, start_choice_line};
use self::skin_chat::{answer_skin_chat_prompt, is_wide_message, start_skin_chat_prompt};
use self::skin_editor_rows::{
    NewSkinFlow, answer_use_prompt, finish_use_skin, handle_new_skin_key, push_create_row,
    push_new_skin_rows, push_skin_chat_row, run_new_skin_editor, start_new_skin,
};
use self::switch_rows::{cycle_page_size, flip_chat_skin, flip_update_check};
use self::updates_rows::{begin_check, finish_check};
use super::panel::{
    Footer, PlacedBox, Rows, StatusContext, Window, box_width, draw_over_backdrop, is_too_small,
    place_box, place_too_small_message,
};
use crate::color::Rgb;
use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{ActionsBox, ActionsStep, describe_bar, list_bar_items};
use crate::features::issues::form::build_issue_opening;
use crate::features::issues::menu::run_issues_menu;
use crate::features::whats_new::show_current_whats_new;
use crate::log::log_event;
use crate::open_url::{open_in_text_editor, open_url};
use crate::settings::{Settings, describe_save_failure};
use crate::setup::env::SetupEnv;
use crate::setup::update::fetch_latest_for;
use crate::skin::{Colors, Skin, SkinEntry, list_skins};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Mark, Painter};
use crate::updates::offer::UpdateSession;

pub mod actions_list;
pub mod change_log;
pub mod setup_rows;
pub mod setup_view;
pub mod skin_chat;
pub mod skin_editor_rows;
pub mod switch_rows;
pub mod updates_rows;

const SUBJECT: &str = "settings panel";

pub struct SettingsInput<'a> {
    pub skins: &'a [SkinEntry],
    pub settings: &'a Settings,
    pub model: &'a SetupModel,
    pub active_skin: &'a str,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
    pub message: Option<&'a str>,
    pub new_skin: Option<&'a NewSkinFlow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsState {
    pub selected: usize,
    pub message: Option<String>,
    pub found_update: Option<String>,
    pub skin_chat_prompt: Option<String>,
    pub is_replacing_skill: bool,
    pub use_prompt: Option<String>,
    pub new_skin: Option<NewSkinFlow>,
}

impl SettingsState {
    pub fn is_asking_skin_chat(&self) -> bool {
        self.skin_chat_prompt.is_some() && self.skin_chat_prompt == self.message
    }

    pub fn drop_skin_chat_prompt(&mut self) {
        if self.is_asking_skin_chat() {
            self.message = None;
        }
        self.skin_chat_prompt = None;
        self.is_replacing_skill = false;
        self.drop_use_prompt();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsStep {
    Stay,
    Redraw,
    Close,
    Apply(usize),
    CheckUpdates,
    OfferUpdate,
    OpenWhatsNew,
    StartSkinChat,
    OpenEditor,
    UseNewSkin,
    OpenIssues,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsResult {
    Closed,
    SwitchSkin(String),
    StartSkinChat,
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

    fn push_setup(&mut self, list: &[SetupRow]) {
        let source = SetupSource {
            model: self.input.model,
            is_animated: self.input.settings.animations,
            is_chat_skin: self.input.settings.chat_skin,
            is_update_check: self.input.settings.update_check,
            page_size: self.input.settings.page_size,
            skin: self.input.active_skin,
        };
        push_setup_rows(
            &mut self.rows,
            self.input.painter,
            self.input.colors,
            &source,
            (list, self.selected),
        );
    }

    fn push_skins(&mut self, first_row: usize) {
        let colors = self.input.colors;
        self.rows.push_heading("Skins");
        if self.input.skins.is_empty() {
            self.rows.push_text(colors.dim, "  no skins found");
        }
        for (index, entry) in self.input.skins.iter().enumerate() {
            self.push_skin(first_row + index, entry);
        }
        let create_row = first_row + self.input.skins.len();
        push_create_row(&mut self.rows, colors, create_row == self.selected);
        if let Some(flow) = self.input.new_skin {
            push_new_skin_rows(&mut self.rows, colors, flow);
        }
        push_skin_chat_row(&mut self.rows, colors, create_row + 1 == self.selected);
    }

    fn push_skin(&mut self, row: usize, entry: &SkinEntry) {
        let colors = self.input.colors;
        let mut line = start_choice_line(&mut self.rows, colors, row == self.selected);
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
        let mark = format!("    {} ", self.rows.glyph(Mark::Fail));
        self.rows
            .push_wrapped(colors.accent, &mark, &issue.to_string());
    }

    fn build(mut self) -> Rows<'a> {
        let list = self.input.model.list_panel_rows();
        self.push_setup(&list);
        self.rows.push_blank();
        self.push_skins(list.len());
        self.push_wide_message();
        self.rows
    }

    fn push_wide_message(&mut self) {
        let Some(message) = self.input.message else {
            return;
        };
        if !is_wide_message(message, self.rows.width) {
            return;
        }
        self.rows.push_blank();
        for part in crate::text::wrap(message, self.rows.width, 4) {
            self.rows.push_text(self.input.colors.accent, &part);
        }
    }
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
    let settings_bar = describe_bar(&list_bar_items(&list_settings_actions()));
    let footer = match input
        .message
        .filter(|message| !is_wide_message(message, inner_width(size.0)))
    {
        Some(message) => Footer {
            text: message,
            color: input.colors.accent,
        },
        None => Footer {
            text: &settings_bar,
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

fn inner_width(columns: usize) -> usize {
    box_width(columns).saturating_sub(4)
}

fn save_after_change(state: &mut SettingsState, settings: &Settings, launcher_dir: &Path) {
    state.message = settings
        .save(launcher_dir)
        .err()
        .map(|error| describe_save_failure(launcher_dir, &error));
}

fn flip_animations(
    state: &mut SettingsState,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> SettingsStep {
    settings.animations = !settings.animations;
    save_after_change(state, settings, launcher_dir);
    log_event(
        launcher_dir,
        &format!("settings animations={}", switch_word(settings.animations)),
    );
    SettingsStep::Redraw
}

fn handle_control_key(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &SetupModel,
    code: KeyCode,
) -> SettingsStep {
    match code {
        KeyCode::Char('c' | 'o') => SettingsStep::Close,
        KeyCode::Char('a') => flip_animations(state, settings, &model.env.launcher_dir),
        _ => SettingsStep::Stay,
    }
}

fn move_selection(state: &mut SettingsState, step: isize, row_count: usize) -> SettingsStep {
    state.selected = (state.selected as isize + step).rem_euclid(row_count as isize) as usize;
    SettingsStep::Redraw
}

fn change_setup_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    change: (SetupRow, Direction),
) -> SettingsStep {
    let (row, direction) = change;
    if !model.change_row(row, direction) {
        return SettingsStep::Stay;
    }
    state.message = None;
    if !model.apply_changes(settings) {
        model.revert_failed_rows();
    }
    SettingsStep::Redraw
}

fn change_selected_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    direction: Direction,
) -> SettingsStep {
    let Some(row) = model.list_panel_rows().get(state.selected).copied() else {
        return SettingsStep::Stay;
    };
    let step = match row {
        SetupRow::Animations => flip_animations(state, settings, &model.env.launcher_dir),
        SetupRow::ChatSkin => flip_chat_skin(state, settings, &model.env.launcher_dir),
        SetupRow::ChatsPerPage => {
            cycle_page_size(state, settings, &model.env.launcher_dir, direction)
        }
        SetupRow::AutoUpdate => flip_update_check(state, settings, &model.env.launcher_dir),
        SetupRow::CheckNow | SetupRow::WhatsNew | SetupRow::ReportIssue => SettingsStep::Stay,
        _ => change_setup_row(state, settings, model, (row, direction)),
    };
    if step == SettingsStep::Redraw {
        log_row_change(row, settings, model);
    }
    step
}

fn press_enter_on_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
) -> SettingsStep {
    let row = model.list_panel_rows().get(state.selected).copied();
    match (row, &state.found_update) {
        (Some(SetupRow::CheckNow), Some(_)) => SettingsStep::OfferUpdate,
        (Some(SetupRow::CheckNow), None) => SettingsStep::CheckUpdates,
        (Some(SetupRow::WhatsNew), _) => SettingsStep::OpenWhatsNew,
        (Some(SetupRow::ReportIssue), _) => SettingsStep::OpenIssues,
        _ => change_selected_row(state, settings, model, Direction::Forward),
    }
}

fn choose_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    skin_count: usize,
) -> SettingsStep {
    let Some(skin_index) = state.selected.checked_sub(model.list_panel_rows().len()) else {
        return press_enter_on_row(state, settings, model);
    };
    match skin_index.checked_sub(skin_count) {
        Some(0) => start_new_skin(state),
        Some(_) => start_skin_chat_prompt(state, model),
        None => SettingsStep::Apply(skin_index),
    }
}

pub fn handle_settings_key(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    key: KeyEvent,
    skin_count: usize,
) -> SettingsStep {
    let answered = answer_skin_chat_prompt(state, model, key)
        .or_else(|| answer_use_prompt(state, key))
        .or_else(|| handle_new_skin_key(state, &model.env.launcher_dir, key));
    if let Some(step) = answered {
        return step;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return handle_control_key(state, settings, model, key.code);
    }
    let row_count = model.list_panel_rows().len() + skin_count + 2;
    match key.code {
        KeyCode::Esc => SettingsStep::Close,
        KeyCode::Up => move_selection(state, -1, row_count),
        KeyCode::Down => move_selection(state, 1, row_count),
        KeyCode::Enter => choose_row(state, settings, model, skin_count),
        KeyCode::Left => change_selected_row(state, settings, model, Direction::Backward),
        KeyCode::Char(' ') | KeyCode::Right => {
            change_selected_row(state, settings, model, Direction::Forward)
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
    updates: &mut UpdateSession,
) -> SettingsResult {
    let mut skins = list_menu_skins(context);
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let opened_size = session.size();
    let mut model = SetupModel::open(SetupEnv::detect(context.launcher_dir), settings, false);
    let mut state = SettingsState::default();
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    let mut pending: Option<Receiver<Result<String, String>>> = None;
    loop {
        if session.size() != opened_size {
            return SettingsResult::Closed;
        }
        if finish_check(&mut state, &mut pending, env!("CARGO_PKG_VERSION")) {
            needs_draw = true;
        }
        if needs_draw {
            let input = SettingsInput {
                skins: &skins,
                settings,
                model: &model,
                active_skin: context.active_skin,
                colors: &skin.colors,
                painter: &painter,
                message: state.message.as_deref(),
                new_skin: state.new_skin.as_ref(),
            };
            let placed = place_settings_box(&input, opened_size, state.selected);
            draw_over_backdrop(session, backdrop, &placed);
            draw_actions_box(
                session,
                &actions,
                &list_settings_actions(),
                opened_size,
                &skin.colors,
                &painter,
            );
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        if let Some(actions_step) =
            actions.take_input(&received, &list_settings_actions(), opened_size.1)
        {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => {
                handle_settings_key(&mut state, settings, &mut model, key, skins.len())
            }
            Input::Wheel(_) if state.new_skin.is_some() => SettingsStep::Stay,
            Input::Wheel(step) => {
                state.drop_skin_chat_prompt();
                let row_count = model.list_panel_rows().len() + skins.len() + 2;
                move_selection(&mut state, isize::from(step), row_count)
            }
            Input::Resize(..) => SettingsStep::Close,
            Input::Click { .. } => {
                state.drop_skin_chat_prompt();
                SettingsStep::Redraw
            }
        };
        match step {
            SettingsStep::Stay => {}
            SettingsStep::Redraw => needs_draw = true,
            SettingsStep::Close => return SettingsResult::Closed,
            SettingsStep::CheckUpdates => {
                if pending.is_none() {
                    let kind = updates.kind;
                    let launcher_dir = context.launcher_dir.to_path_buf();
                    pending = Some(begin_check(&mut state, launcher_dir, move || {
                        fetch_latest_for(kind)
                    }));
                }
                needs_draw = true;
            }
            SettingsStep::OfferUpdate => {
                if let Some(latest) = state.found_update.take() {
                    updates.request_offer(latest);
                }
                return SettingsResult::Closed;
            }
            SettingsStep::OpenWhatsNew => {
                show_current_whats_new(session, &skin.colors, &painter);
                needs_draw = true;
            }
            SettingsStep::StartSkinChat => return SettingsResult::StartSkinChat,
            SettingsStep::OpenEditor => {
                run_new_skin_editor(session, &mut state, &model, (context, skin));
                skins = list_menu_skins(context);
                needs_draw = true;
            }
            SettingsStep::UseNewSkin => return finish_use_skin(&mut state),
            SettingsStep::OpenIssues => {
                if let Some(choice) = run_issues_menu(session, backdrop, &skin.colors, &painter) {
                    let opening = build_issue_opening(
                        choice,
                        context.launcher_dir,
                        &session.caps.terminal,
                        context.active_skin,
                    );
                    open_url(&opening.url);
                    if let Some(log_file) = &opening.log_file {
                        open_in_text_editor(log_file);
                    }
                    state.message = Some(opening.message);
                }
                needs_draw = true;
            }
            SettingsStep::Apply(index) => {
                return match pick_new_skin(&skins, index, context.active_skin) {
                    Some(name) => SettingsResult::SwitchSkin(name),
                    None => SettingsResult::Closed,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod setup_rows_tests;

#[cfg(test)]
mod updates_rows_tests;

#[cfg(test)]
mod setup_rows_ccl_tests;

#[cfg(test)]
mod switch_rows_tests;

#[cfg(test)]
mod issues_row_tests;
