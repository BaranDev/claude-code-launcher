use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::chats::retention::DEFAULT_KEEP_DAYS;
use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use crate::features::settings_panel::setup_rows::{Direction, SetupModel, SetupRow};
use crate::features::settings_panel::setup_view::{SetupSource, find_row_hint, push_setup_rows};
use crate::scene::{Frame, ImageSet, Scene};
use crate::settings::{PAGE_SIZES, Settings, describe_save_failure};
use crate::setup::env::SetupEnv;
use crate::skin::{Colors, Skin, list_skins};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Mark, Painter};

pub struct WelcomeScreen {
    pub model: SetupModel,
    pub rows: Vec<SetupRow>,
    pub selected: usize,
    pub is_animated: bool,
    pub skins: Vec<String>,
    pub skin_index: usize,
    pub message: Option<String>,
}

pub struct WelcomeInput<'a> {
    pub name: &'a str,
    pub colors: &'a Colors,
    pub painter: &'a Painter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeStep {
    Stay,
    Redraw,
    Start,
    Skip,
}

fn cycle_index(index: usize, count: usize, direction: Direction) -> usize {
    match direction {
        Direction::Forward => (index + 1) % count,
        Direction::Backward => (index + count - 1) % count,
    }
}

impl WelcomeScreen {
    pub fn new(model: SetupModel, settings: &Settings, mut skins: Vec<String>) -> WelcomeScreen {
        if !skins.contains(&settings.skin) {
            skins.push(settings.skin.clone());
        }
        let skin_index = skins.iter().position(|name| *name == settings.skin);
        WelcomeScreen {
            rows: crate::features::settings_panel::setup_rows::list_setup_rows(
                model.env.is_windows,
            ),
            model,
            selected: 0,
            is_animated: settings.animations,
            skins,
            skin_index: skin_index.unwrap_or_default(),
            message: None,
        }
    }

    fn move_selection(&mut self, step: isize) -> WelcomeStep {
        let count = self.rows.len() as isize;
        self.selected = (self.selected as isize + step).rem_euclid(count) as usize;
        WelcomeStep::Redraw
    }

    fn change_selected(&mut self, direction: Direction) -> WelcomeStep {
        let row = self.rows[self.selected];
        let is_changed = match row {
            SetupRow::Animations => {
                self.is_animated = !self.is_animated;
                true
            }
            SetupRow::Skin => {
                self.skin_index = cycle_index(self.skin_index, self.skins.len(), direction);
                true
            }
            SetupRow::Ccl
            | SetupRow::Profile
            | SetupRow::TabStatus
            | SetupRow::ChatSkin
            | SetupRow::ChatsPerPage
            | SetupRow::KeepChats
            | SetupRow::UsageLimits
            | SetupRow::NewView
            | SetupRow::ChatAlerts
            | SetupRow::Companion
            | SetupRow::AutoUpdate
            | SetupRow::Accounts
            | SetupRow::Skills
            | SetupRow::Transfer
            | SetupRow::CheckNow
            | SetupRow::Tutorial
            | SetupRow::WhatsNew
            | SetupRow::ReportIssue
            | SetupRow::Privacy => self.model.change_row(row, direction),
        };
        match is_changed {
            true => WelcomeStep::Redraw,
            false => WelcomeStep::Stay,
        }
    }
}

pub fn list_welcome_actions(painter: &Painter) -> Vec<ActionGroup> {
    let moves = match painter.is_unicode() {
        true => format!("{}{}", painter.glyph(Mark::Up), painter.glyph(Mark::Down)),
        false => "Up/Down".to_string(),
    };
    vec![
        ActionGroup::new(
            "Setup",
            vec![
                ActionItem::on_bar(&moves, "move"),
                ActionItem::on_bar("space", "change"),
                ActionItem::on_bar("enter", "start"),
                ActionItem::on_bar("esc", "skip"),
                ActionItem::new("left/right", "change"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

pub fn find_footer_text(painter: &Painter) -> String {
    describe_bar(&list_bar_items(&list_welcome_actions(painter)))
}

pub fn place_welcome_box(
    input: &WelcomeInput,
    screen: &WelcomeScreen,
    size: (usize, usize),
) -> PlacedBox {
    let (painter, colors) = (input.painter, input.colors);
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "welcome screen");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_text(
        colors.text,
        &format!("Hi {}. A few choices before your first chat.", input.name),
    );
    rows.push_text(colors.dim, "You can change any of them later with Ctrl+O.");
    let source = SetupSource {
        model: &screen.model,
        is_animated: screen.is_animated,
        is_chat_skin: false,
        is_update_check: false,
        page_size: PAGE_SIZES[0],
        keep_days: DEFAULT_KEEP_DAYS,
        has_usage_limits: true,
        has_new_view: false,
        has_chat_alerts: true,
        has_companion: true,
        missing_for_tabs: None,
        skin: &screen.skins[screen.skin_index],
        has_skin_page: false,
    };
    push_setup_rows(
        &mut rows,
        painter,
        colors,
        &source,
        (&screen.rows, screen.selected),
    );
    let footer_text = find_footer_text(painter);
    let hint = find_row_hint(&source, &screen.rows, screen.selected);
    let footer = Footer {
        key_rows: 1,
        note: Some(match &screen.message {
            Some(message) => (message, colors.accent),
            None => (&hint, colors.text),
        }),
        keys: &footer_text,
    };
    place_box(
        painter,
        colors,
        size,
        "Welcome to Claude Launcher",
        &rows,
        Window::Follow,
        &footer,
    )
}

pub fn handle_welcome_key(screen: &mut WelcomeScreen, key: KeyEvent) -> WelcomeStep {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return match key.code {
            KeyCode::Char('c') => WelcomeStep::Skip,
            _ => WelcomeStep::Stay,
        };
    }
    match key.code {
        KeyCode::Esc => WelcomeStep::Skip,
        KeyCode::Enter => WelcomeStep::Start,
        KeyCode::Up => screen.move_selection(-1),
        KeyCode::Down => screen.move_selection(1),
        KeyCode::Left => screen.change_selected(Direction::Backward),
        KeyCode::Right | KeyCode::Char(' ') => screen.change_selected(Direction::Forward),
        _ => WelcomeStep::Stay,
    }
}

pub fn finish_welcome(screen: &mut WelcomeScreen, settings: &mut Settings) -> bool {
    let is_applied = screen.model.apply_changes(settings);
    settings.animations = screen.is_animated;
    settings.skin = screen.skins[screen.skin_index].clone();
    settings.welcome_done = is_applied;
    if is_applied {
        settings.last_run_version = env!("CARGO_PKG_VERSION").to_string();
    }
    let launcher_dir = &screen.model.env.launcher_dir;
    let saved = settings.save(launcher_dir);
    screen.message = saved
        .as_ref()
        .err()
        .map(|error| describe_save_failure(launcher_dir, error));
    is_applied && saved.is_ok()
}

pub fn skip_welcome(screen: &WelcomeScreen, settings: &mut Settings) -> Option<String> {
    settings.welcome_done = true;
    settings.last_run_version = env!("CARGO_PKG_VERSION").to_string();
    let launcher_dir = &screen.model.env.launcher_dir;
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

pub(crate) fn build_backdrop(
    session: &Session,
    skin: &Skin,
    painter: &Painter,
    cache_dir: &Path,
) -> Vec<String> {
    let (width, rows) = session.size();
    let (images, _issues) = ImageSet::load(skin, session.caps.colors, width, rows, cache_dir);
    let scene = Scene::new(skin, width, rows);
    let mut canvas = scene.render(skin, &images, &Frame::at(2.0));
    session.melt_edges(&mut canvas);
    canvas.to_lines(painter)
}

fn draw_welcome(session: &mut Session, input: &WelcomeInput, screen: &WelcomeScreen) {
    let placed = place_welcome_box(input, screen, session.size());
    draw_over_backdrop(session, &placed);
}

pub fn run_welcome(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    name: &str,
    skin: &Skin,
) -> Option<String> {
    let model = SetupModel::open(SetupEnv::detect(launcher_dir), settings, true);
    let skins = list_skins(launcher_dir)
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    let mut screen = WelcomeScreen::new(model, settings, skins);
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let input = WelcomeInput {
        name,
        colors: &skin.colors,
        painter: &painter,
    };
    let cache_dir = launcher_dir.join("cache");
    session.backdrop = build_backdrop(session, skin, &painter, &cache_dir);
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    loop {
        if needs_draw {
            draw_welcome(session, &input, &screen);
            let groups = list_welcome_actions(&painter);
            draw_actions_box(
                session,
                &actions,
                &groups,
                session.size(),
                &skin.colors,
                &painter,
            );
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        if matches!(received, Input::Resize(..)) {
            actions.close();
        }
        let groups = list_welcome_actions(&painter);
        if let Some(actions_step) = actions.take_input(&received, &groups, session.size().1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => handle_welcome_key(&mut screen, key),
            Input::Wheel(step) => screen.move_selection(isize::from(step)),
            Input::Resize(..) => {
                session.backdrop = build_backdrop(session, skin, &painter, &cache_dir);
                WelcomeStep::Redraw
            }
            Input::Click { .. } => WelcomeStep::Stay,
        };
        match step {
            WelcomeStep::Stay => {}
            WelcomeStep::Redraw => needs_draw = true,
            WelcomeStep::Skip => return skip_welcome(&screen, settings),
            WelcomeStep::Start if is_too_small(session.size()) => {}
            WelcomeStep::Start => {
                needs_draw = true;
                if finish_welcome(&mut screen, settings) {
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
