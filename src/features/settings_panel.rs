use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use self::actions_list::list_settings_actions;
use self::change_log::{log_row_change, switch_word};
use self::setup_rows::{Direction, SetupModel, SetupRow};
use self::skin_chat::{SkinQuestion, answer_skin_chat_prompt, start_skin_chat_prompt};
use self::skin_editor_rows::{
    NewSkinFlow, answer_use_prompt, finish_use_skin, handle_new_skin_key, point_at_start,
    run_new_skin_editor, start_new_skin,
};
use self::switch_rows::{
    cycle_page_size, flip_chat_alerts, flip_chat_skin, flip_companion, flip_new_view,
    flip_update_check, flip_usage_limits, lengthen_keep_limit,
};
use self::updates_rows::{begin_check, finish_check};
use super::panel::{PlacedBox, StatusContext, draw_over_backdrop};
use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{ActionsBox, ActionsStep};
use crate::features::issues::form::build_issue_opening;
use crate::features::issues::menu::run_issues_menu;
use crate::features::manager_intro::TUTORIAL_URL;
use crate::features::tools::{HomeTool, ToolsEnd};
use crate::features::whats_new::show_current_whats_new;
use crate::log::log_event;
use crate::open_url::{open_in_text_editor, open_url};
use crate::settings::{Settings, describe_save_failure};
use crate::setup::env::SetupEnv;
use crate::setup::update::fetch_latest_for;
use crate::skin::{Colors, Skin, SkinEntry, list_skins};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::updates::offer::UpdateSession;

pub mod actions_list;
pub mod change_log;
mod panel_box;
pub mod setup_rows;
pub mod setup_view;
pub mod skin_chat;
pub mod skin_editor_rows;
pub mod switch_rows;
pub mod updates_rows;

pub use panel_box::place_settings_box;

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
    pub is_in_skins: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsState {
    pub selected: usize,
    pub is_in_skins: bool,
    pub open_chats: usize,
    pub message: Option<String>,
    pub found_update: Option<String>,
    pub skin_chat_prompt: Option<String>,
    pub skin_question: SkinQuestion,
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
        self.skin_question = SkinQuestion::StartChat;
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
    OpenTutorial,
    OpenPrivacy,
    OpenWhatsNew,
    StartSkinChat,
    OpenEditor,
    UseNewSkin,
    OpenIssues,
    LeaveNewView,
    OpenTool(HomeTool),
}

pub type ToolOpener<'a> = dyn FnMut(&mut Session, HomeTool) -> ToolsEnd + 'a;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsResult {
    Closed,
    Tool(ToolsEnd),
    SwitchSkin(String),
    StartSkinChat,
    LeaveNewView,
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

fn list_rows(state: &SettingsState, model: &SetupModel) -> Vec<SetupRow> {
    match state.is_in_skins {
        true => Vec::new(),
        false => model.list_panel_rows(),
    }
}

fn count_rows(state: &SettingsState, model: &SetupModel, skin_count: usize) -> usize {
    match state.is_in_skins {
        true => skin_count + 2,
        false => model.list_panel_rows().len(),
    }
}

fn open_skins(state: &mut SettingsState) -> SettingsStep {
    state.is_in_skins = true;
    state.selected = 0;
    state.message = None;
    SettingsStep::Redraw
}

fn go_back(state: &mut SettingsState) -> SettingsStep {
    if !state.is_in_skins {
        return SettingsStep::Close;
    }
    state.is_in_skins = false;
    state.selected = 0;
    state.message = None;
    SettingsStep::Redraw
}

fn move_selection(state: &mut SettingsState, step: isize, row_count: usize) -> SettingsStep {
    state.message = None;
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
    let Some(row) = list_rows(state, model).get(state.selected).copied() else {
        return SettingsStep::Stay;
    };
    let step = match row {
        SetupRow::Animations => flip_animations(state, settings, &model.env.launcher_dir),
        SetupRow::ChatSkin => flip_chat_skin(state, settings, &model.env.launcher_dir),
        SetupRow::ChatsPerPage => {
            cycle_page_size(state, settings, &model.env.launcher_dir, direction)
        }
        SetupRow::KeepChats => lengthen_keep_limit(state, &model.env.claude_dir, direction),
        SetupRow::UsageLimits => flip_usage_limits(state, settings, &model.env.launcher_dir),
        SetupRow::NewView => flip_new_view(state, settings, model),
        SetupRow::Companion => flip_companion(state, settings, &model.env.launcher_dir),
        SetupRow::ChatAlerts => flip_chat_alerts(state, settings, &model.env.launcher_dir),
        SetupRow::AutoUpdate => flip_update_check(state, settings, &model.env.launcher_dir),
        SetupRow::Skin => open_skins(state),
        SetupRow::Accounts
        | SetupRow::Skills
        | SetupRow::Transfer
        | SetupRow::CheckNow
        | SetupRow::Tutorial
        | SetupRow::WhatsNew
        | SetupRow::ReportIssue
        | SetupRow::Privacy => SettingsStep::Stay,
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
    let row = list_rows(state, model).get(state.selected).copied();
    match (row, &state.found_update) {
        (Some(SetupRow::CheckNow), Some(_)) => SettingsStep::OfferUpdate,
        (Some(SetupRow::CheckNow), None) => SettingsStep::CheckUpdates,
        (Some(SetupRow::Tutorial), _) => SettingsStep::OpenTutorial,
        (Some(SetupRow::WhatsNew), _) => SettingsStep::OpenWhatsNew,
        (Some(SetupRow::ReportIssue), _) => SettingsStep::OpenIssues,
        (Some(SetupRow::Privacy), _) => SettingsStep::OpenPrivacy,
        (Some(SetupRow::Accounts), _) => SettingsStep::OpenTool(HomeTool::Accounts),
        (Some(SetupRow::Skills), _) => SettingsStep::OpenTool(HomeTool::Skills),
        (Some(SetupRow::Transfer), _) => SettingsStep::OpenTool(HomeTool::Transfer),
        _ => change_selected_row(state, settings, model, Direction::Forward),
    }
}

fn choose_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    skin_count: usize,
) -> SettingsStep {
    if !state.is_in_skins {
        return press_enter_on_row(state, settings, model);
    }
    match state.selected.checked_sub(skin_count) {
        Some(0) => start_new_skin(state),
        Some(_) => start_skin_chat_prompt(state, model),
        None => SettingsStep::Apply(state.selected),
    }
}

pub fn click_row(
    state: &mut SettingsState,
    settings: &mut Settings,
    model: &mut SetupModel,
    choice: Option<usize>,
    skin_count: usize,
) -> SettingsStep {
    if state.new_skin.is_some() {
        let start = choice.and_then(|choice| choice.checked_sub(skin_count + 1));
        if !point_at_start(state, start) {
            return SettingsStep::Stay;
        }
        let enter = KeyEvent::from(KeyCode::Enter);
        return handle_settings_key(state, settings, model, enter, skin_count);
    }
    state.drop_skin_chat_prompt();
    let Some(choice) = choice else {
        return SettingsStep::Redraw;
    };
    state.selected = choice;
    let enter = KeyEvent::from(KeyCode::Enter);
    handle_settings_key(state, settings, model, enter, skin_count)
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
    let row_count = count_rows(state, model, skin_count);
    match key.code {
        KeyCode::Esc => go_back(state),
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
    skin: &Skin,
    context: &StatusContext,
    (settings, open_chats): (&mut Settings, usize),
    updates: &mut UpdateSession,
    open_tool: &mut ToolOpener,
) -> SettingsResult {
    let mut skins = list_menu_skins(context);
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let opened_size = session.size();
    let mut model = SetupModel::open(SetupEnv::detect(context.launcher_dir), settings, false);
    let mut state = SettingsState {
        open_chats,
        ..SettingsState::default()
    };
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    let mut pending: Option<Receiver<Result<String, String>>> = None;
    let mut placed = PlacedBox::default();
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
                is_in_skins: state.is_in_skins,
            };
            placed = place_settings_box(&input, opened_size, state.selected);
            draw_over_backdrop(session, &placed);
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
                let row_count = count_rows(&state, &model, skins.len());
                move_selection(&mut state, isize::from(step), row_count)
            }
            Input::Resize(..) => SettingsStep::Close,
            Input::Click { col, row } => {
                let choice = placed.find_choice(col, row);
                click_row(&mut state, settings, &mut model, choice, skins.len())
            }
        };
        match step {
            SettingsStep::Stay => {}
            SettingsStep::Redraw => needs_draw = true,
            SettingsStep::Close => return SettingsResult::Closed,
            SettingsStep::LeaveNewView => return SettingsResult::LeaveNewView,
            SettingsStep::OpenTool(tool) => {
                state.message = match open_tool(session, tool) {
                    ToolsEnd::Closed => None,
                    ToolsEnd::Notice(text) | ToolsEnd::Problem(text) => Some(text),
                    end => return SettingsResult::Tool(end),
                };
                needs_draw = true;
            }
            SettingsStep::CheckUpdates => {
                if pending.is_none() {
                    let kind = updates.kind;
                    let launcher_dir = context.launcher_dir.to_path_buf();
                    pending = Some(begin_check(&mut state, launcher_dir, kind, move || {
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
            SettingsStep::OpenTutorial => {
                open_url(TUTORIAL_URL);
                state.message = Some("The tutorial opens in your browser.".to_string());
                needs_draw = true;
            }
            SettingsStep::OpenPrivacy => {
                open_url("https://github.com/BaranDev/claude-code-launcher/blob/main/PRIVACY.md");
                state.message = Some("The privacy page opens in your browser.".to_string());
                needs_draw = true;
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
                if let Some(choice) = run_issues_menu(session, &skin.colors, &painter) {
                    let opening = build_issue_opening(
                        choice,
                        context.launcher_dir,
                        &session.caps.terminal,
                        context.active_skin,
                    );
                    open_url(&opening.url);
                    if let Some(log_file) = &opening.log_file {
                        let _ = open_in_text_editor(log_file);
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
