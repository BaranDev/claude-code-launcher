use std::path::Path;
use std::time::Duration;

use super::layout::compute_layout;
use super::render::is_list_sliding;
use super::run::{draw_picker_actions, queue_area};
use super::{Action, Outcome, Picker, render_picker};
use crate::chats::Chat;
use crate::chats::trash::restore_from_trash;
use crate::features::popups::{PopupChange, Popups};
use crate::log::{log_event, shorten_id};
use crate::settings::Settings;
use crate::skin::Skin;
use crate::term::Painter;
use crate::term::input::poll_input;
use crate::term::session::Session;

pub(super) struct DeletedEnd {
    pub has_restored: bool,
    pub outcome: Option<Outcome>,
}

impl Picker {
    pub fn show_deleted(&mut self, chats: &[Chat]) {
        self.is_deleted_view = true;
        self.note_restorable(chats);
        self.update_hits(chats);
    }

    fn note_restorable(&mut self, chats: &[Chat]) {
        self.restorable = (0..chats.len())
            .filter(|&index| chats[index].is_in_trash)
            .collect();
    }

    pub(super) fn is_selected_restorable(&self) -> bool {
        self.find_selected_chat()
            .is_some_and(|index| self.restorable.contains(&index))
    }

    pub(super) fn choose_deleted_chat(&mut self, chats: &[Chat]) -> Action {
        let Some(index) = self.find_selected_chat() else {
            return Action::None;
        };
        let Some(chat) = chats.get(index) else {
            return Action::None;
        };
        if chat.is_in_trash {
            return self.restore_chat(index, chat);
        }
        if Path::new(&chat.dir).is_dir() {
            return self.start_chat_in(chat.dir.clone());
        }
        self.show_error(format!("folder is gone: {}", chat.dir));
        Action::Redraw
    }

    fn restore_chat(&mut self, index: usize, chat: &Chat) -> Action {
        match restore_from_trash(&self.launcher_dir, &chat.id) {
            Ok(()) => {
                log_event(
                    &self.launcher_dir,
                    &format!("chat_restore id={}", shorten_id(&chat.id)),
                );
                self.removed_chat = Some(index);
                self.show_notice("Restored. Esc goes back to your chats.");
            }
            Err(error) => self.show_error(format!("could not restore the chat, {error}")),
        }
        Action::Redraw
    }
}

pub(super) fn run_deleted_view(
    session: &mut Session,
    chats: &mut Vec<Chat>,
    skin: &Skin,
    build_header: &dyn Fn(usize) -> Vec<String>,
    launcher_dir: &Path,
    painter: &Painter,
    (popups, settings): (&mut Popups, &Settings),
) -> DeletedEnd {
    let mut picker = Picker::new();
    launcher_dir.clone_into(&mut picker.launcher_dir);
    picker.show_deleted(chats);
    let mut size = (0, 0);
    let mut header = Vec::new();
    let mut needs_draw = true;
    let mut is_sliding = false;
    let mut has_restored = false;
    loop {
        let current_size = session.size();
        if current_size != size {
            size = current_size;
            header = build_header(size.0);
            session.clear();
            needs_draw = true;
        }
        if let Some(popup) = picker.take_popup() {
            popups.show(popup);
        }
        let popup_change = popups.update_on_home(size, settings, (&skin.colors, painter));
        needs_draw |= popup_change == PopupChange::Places;
        let layout = compute_layout(picker.message.is_some(), size, true, true);
        if needs_draw {
            let rows = render_picker(&picker, chats, skin, &header, &layout, painter);
            session.queue_rows(&rows, 0);
            session.backdrop = rows;
            draw_picker_actions(session, &picker, true, size, skin, painter);
            is_sliding = is_list_sliding(&picker, chats, skin, &layout, painter);
        }
        if needs_draw || popup_change == PopupChange::Cards {
            popups.draw_over(session);
        }
        needs_draw = false;
        let wait = Duration::from_millis(match is_sliding {
            true => 150,
            false => 500,
        });
        let input = poll_input(popups.find_wait(wait));
        if input.is_none() && is_sliding && !picker.is_actions_open() {
            let rows = render_picker(&picker, chats, skin, &header, &layout, painter);
            queue_area(session, &rows, layout.list_area());
            popups.draw_over(session);
        }
        let Some(input) = input else {
            continue;
        };
        let action = picker.handle(input, chats, &layout, Path::new(""));
        if picker.apply_removed_chat(chats) {
            picker.note_restorable(chats);
            has_restored = true;
        }
        let outcome = match action {
            Action::Done(outcome) => Some(outcome),
            Action::OpenDeleted => None,
            Action::None => continue,
            _ => {
                needs_draw = true;
                continue;
            }
        };
        return DeletedEnd {
            has_restored,
            outcome,
        };
    }
}
