use std::path::Path;
use std::time::Duration;

use super::layout::compute_layout;
use super::organize_keys::load_organization;
use super::{Action, Outcome, Picker, header_lines, panels, render_picker};
use crate::chats::Chat;
use crate::features::panel::StatusContext;
use crate::features::update_prompt::PromptState;
use crate::features::update_prompt::run::{PromptExit, PromptScene, run_update_prompt};
use crate::scene::ImageSet;
use crate::settings::Settings;
use crate::skin::{Skin, SkinIssue};
use crate::term::input::{Input, poll_input};

use super::footer::is_footer_sliding;
use super::intro_replay::replay_intro;
use crate::term::session::Session;
use crate::term::{ColorMode, Painter};
use crate::updates::offer::UpdateSession;

fn draw_picker_actions(
    session: &mut Session,
    picker: &Picker,
    has_chats: bool,
    size: (usize, usize),
    skin: &Skin,
    painter: &Painter,
) {
    let Some(placed) = picker.place_actions(has_chats, size, &skin.colors, painter) else {
        return;
    };
    session.draw_block(&placed.rows, placed.left, placed.top);
}

pub fn load_header_images(
    skin: &Skin,
    mode: ColorMode,
    cache_dir: &Path,
) -> (ImageSet, Vec<SkinIssue>) {
    ImageSet::load_for_header(skin, mode, 34, 8, cache_dir)
}

#[allow(clippy::too_many_arguments)]
pub fn run_picker(
    session: &mut Session,
    chats: &mut [Chat],
    skin: &Skin,
    images: &ImageSet,
    settings: &mut Settings,
    name: &str,
    status: &StatusContext,
    updates: &mut UpdateSession,
) -> Outcome {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let home = std::env::home_dir().unwrap_or_default();
    let now = jiff::Zoned::now();
    let has_chats = !chats.is_empty();
    let mut picker = Picker::new();
    picker.has_animations = settings.animations;
    picker.page_size = settings.page_size;
    status.launcher_dir.clone_into(&mut picker.launcher_dir);
    picker.organization = load_organization(status.launcher_dir, chats);
    home.clone_into(&mut picker.home);
    picker.open(chats);
    if let Some(failure) = updates.failure.clone() {
        picker.show_error(failure);
    }
    let mut size = (0, 0);
    let mut header = Vec::new();
    let mut needs_draw = true;
    loop {
        let current_size = session.size();
        if current_size != size {
            size = current_size;
            let header_width = size.0.saturating_sub(4);
            header = header_lines(
                chats,
                skin,
                images,
                &painter,
                header_width,
                name,
                now.hour() as u8,
                now.date(),
            );
            session.clear();
            needs_draw = true;
        }
        let layout = compute_layout(
            picker.message.is_some(),
            size,
            has_chats,
            picker.is_folder_view,
        );
        if needs_draw {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.draw_rows(&rows, 0);
            draw_picker_actions(session, &picker, has_chats, size, skin, &painter);
            needs_draw = false;
        }
        updates.poll();
        let offer = updates.take_offer(
            &settings.skip_version,
            updates.has_seen_keys,
            updates.is_first_picker,
        );
        if let Some(latest) = offer {
            let backdrop = render_picker(&picker, chats, skin, &header, &layout, &painter);
            let scene = PromptScene {
                backdrop: &backdrop,
                colors: &skin.colors,
                painter: &painter,
            };
            let state = PromptState::new(latest.clone(), updates.kind);
            let exit = run_update_prompt(
                session,
                &scene,
                state,
                updates.kind,
                settings,
                status.launcher_dir,
            );
            session.clear();
            needs_draw = true;
            match exit {
                PromptExit::Update => return Outcome::Update { latest },
                PromptExit::Closed(None) => {}
                PromptExit::Closed(Some(message)) => picker.show_error(message),
            }
            continue;
        }
        let hints_row = layout.find_hints_row();
        let is_sliding = is_footer_sliding(&picker, has_chats, &skin.colors, &painter, hints_row.w);
        let wait_ms = match is_sliding {
            true => 150,
            false => 500,
        };
        let input = poll_input(Duration::from_millis(wait_ms));
        if input.is_none() && is_sliding && !picker.is_actions_open() {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.draw_rows(
                rows.get(hints_row.y..=hints_row.y).unwrap_or_default(),
                hints_row.y,
            );
        }
        let Some(input) = input else {
            continue;
        };
        if matches!(input, Input::Key(_)) {
            updates.note_key_pressed();
        }
        let action = picker.handle(input, chats, &layout, &home);
        picker.apply_saved_title(chats);
        panels::save_animations_change(&mut picker, settings, status.launcher_dir);
        match action {
            Action::Done(outcome) => return outcome,
            Action::Redraw => needs_draw = true,
            Action::ReplayIntro => {
                replay_intro(session, skin, name, status.launcher_dir, chats);
                session.clear();
                needs_draw = true;
            }
            Action::OpenStatus | Action::OpenSettings => {
                let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
                let Some(first) = panels::Panel::from_action(&action) else {
                    continue;
                };
                let switched =
                    panels::run_panels(session, &rows, skin, status, settings, updates, first);
                picker.has_animations = settings.animations;
                session.clear();
                needs_draw = true;
                if let Some(outcome) = switched {
                    return outcome;
                }
            }
            Action::None => {}
        }
    }
}
