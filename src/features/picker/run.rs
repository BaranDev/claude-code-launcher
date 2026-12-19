use std::path::Path;
use std::time::Duration;

use super::layout::compute_layout;
use super::{Action, Outcome, Picker, header_lines, panels, render_picker};
use crate::chats::Chat;
use crate::features::panel::StatusContext;
use crate::scene::ImageSet;
use crate::settings::Settings;
use crate::skin::{Skin, SkinIssue};
use crate::term::input::poll_input;
use crate::term::session::Session;
use crate::term::{ColorMode, Painter};

pub fn load_header_images(
    skin: &Skin,
    mode: ColorMode,
    cache_dir: &Path,
) -> (ImageSet, Vec<SkinIssue>) {
    ImageSet::load_for_header(skin, mode, 34, 8, cache_dir)
}

pub fn run_picker(
    session: &mut Session,
    chats: &mut [Chat],
    skin: &Skin,
    images: &ImageSet,
    settings: &mut Settings,
    name: &str,
    status: &StatusContext,
) -> Outcome {
    let painter = Painter::new(session.caps.colors, session.caps.unicode);
    let home = std::env::home_dir().unwrap_or_default();
    let now = jiff::Zoned::now();
    let has_chats = !chats.is_empty();
    let mut picker = Picker::new();
    picker.has_animations = settings.animations;
    home.clone_into(&mut picker.home);
    picker.open(chats);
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
        let layout = compute_layout(picker.message.is_some(), size, has_chats);
        if needs_draw {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.draw_rows(&rows, 0);
            needs_draw = false;
        }
        let Some(input) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let action = picker.handle(input, chats, &layout, &home);
        picker.apply_saved_title(chats);
        panels::save_animations_change(&mut picker, settings, status.launcher_dir);
        match action {
            Action::Done(outcome) => return outcome,
            Action::Redraw => needs_draw = true,
            Action::OpenStatus | Action::OpenSettings => {
                let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
                let Some(first) = panels::Panel::from_action(&action) else {
                    continue;
                };
                let switched = panels::run_panels(session, &rows, skin, status, settings, first);
                picker.has_animations = settings.animations;
                session.clear();
                needs_draw = true;
                if let Some(skin_name) = switched {
                    return Outcome::SwitchSkin(skin_name);
                }
            }
            Action::None => {}
        }
    }
}
