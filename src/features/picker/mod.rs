mod actions_list;
mod complete;
mod create_folder;
mod directory;
mod folder_rows;
mod folder_view;
pub mod folders;
mod footer;
mod header;
mod intro_replay;
mod layout;
mod organize_keys;
mod panels;
mod paths;
mod protocol_dir;
mod query_window;
mod rename;
mod render;
mod render_rows;
mod row_state;
mod rows;
mod run;
mod selection_mode;
mod tabs;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::chats::Chat;
use crate::features::actions::ActionsBox;
use crate::log::{log_event, shorten_id};
use crate::organize::Organization;
use crate::search::scopes::find_scope;
use crate::search::{Hit, Searcher, parse_query};
use crate::settings::PAGE_SIZES;
use crate::term::Caps;
use crate::term::input::Input;
use crate::text::has_tab_or_line_break;

pub use crate::ui::Rect;
pub use complete::Suggestions;
use complete::{accept_suggestion, find_byte_at, find_popup_area, find_suggestions};
pub use create_folder::create_folder;
use folders::FolderList;
pub use header::header_lines;
use layout::find_first_visible_row;
pub use paths::{FolderTarget, find_folder_target, resolve_folder};
use rows::ListRow;

use super::{Feature, Support};
use directory::PickerView;
pub use layout::{Layout, Mode, layout_for};
use rename::RenameState;
pub use render::render_picker;
pub use run::{load_header_images, run_picker};

const NAME_TOKEN: &str = "@name ";
const FOLDER_TOKEN: &str = "@folder ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Resume { dir: String, id: String },
    NewChat { dir: String },
    SwitchSkin(String),
    SkinChat,
    Update { latest: String },
    Leave,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Done(Outcome),
    OpenStatus,
    OpenSettings,
    ReplayIntro,
}

pub struct Picker {
    pub query: String,
    pub cursor: usize,
    pub selected: usize,
    pub scroll: usize,
    pub hits: Vec<Hit>,
    pub message: Option<String>,
    pub is_notice: bool,
    pub last_click: Option<(Instant, usize)>,
    pub has_animations: bool,
    pub suggestions: Option<Suggestions>,
    pub folders: FolderList,
    pub is_folder_view: bool,
    pub opened_at: Instant,
    pub launcher_dir: PathBuf,
    pub organization: Organization,
    pub page_size: usize,
    rows: Vec<ListRow>,
    open_groups: BTreeSet<String>,
    open_branches: BTreeSet<String>,
    view: PickerView,
    marked: BTreeSet<String>,
    selecting: bool,
    shown_rows: usize,
    rename: Option<RenameState>,
    create_target: Option<PathBuf>,
    saved_title: Option<(usize, String)>,
    home: PathBuf,
    dismissed: Option<(usize, usize)>,
    searcher: Searcher,
    actions: ActionsBox,
}

impl Default for Picker {
    fn default() -> Self {
        Self::new()
    }
}

impl Feature for Picker {
    fn name(&self) -> &'static str {
        "Chat list"
    }

    fn support(&self, _caps: &Caps, size: (usize, usize)) -> Support {
        match layout_for(size.0, size.1, true).mode {
            Mode::TooSmall => Support::Unavailable("terminal too small".to_string()),
            Mode::Plain => Support::Fallback("plain list in a small terminal".to_string()),
            Mode::Framed => Support::Full,
        }
    }
}

pub(super) fn is_control_shortcut(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT)
}

fn strip_scope_tokens(query: &str) -> String {
    let kept: Vec<&str> = query
        .split(' ')
        .filter(|word| find_scope(word).is_none())
        .collect();
    kept.join(" ").trim().to_string()
}

impl Picker {
    pub fn new() -> Picker {
        Picker {
            query: NAME_TOKEN.to_string(),
            cursor: NAME_TOKEN.chars().count(),
            selected: 0,
            scroll: 0,
            hits: Vec::new(),
            message: None,
            is_notice: false,
            last_click: None,
            has_animations: true,
            suggestions: None,
            folders: FolderList::new(),
            is_folder_view: false,
            opened_at: Instant::now(),
            launcher_dir: PathBuf::new(),
            organization: Organization::default(),
            page_size: PAGE_SIZES[0],
            rows: Vec::new(),
            open_groups: BTreeSet::new(),
            open_branches: BTreeSet::new(),
            view: PickerView::Chats,
            marked: BTreeSet::new(),
            selecting: false,
            shown_rows: PAGE_SIZES[0],
            rename: None,
            create_target: None,
            saved_title: None,
            home: PathBuf::new(),
            dismissed: None,
            searcher: Searcher::new(),
            actions: ActionsBox::default(),
        }
    }

    pub fn update_hits(&mut self, chats: &[Chat]) {
        let query = parse_query(&self.query);
        self.is_folder_view = query.folders;
        self.hits = match query.folders {
            true => self.search_folders(chats),
            false => self.searcher.search(chats, &query),
        };
        self.shown_rows = self.page_size;
        self.rebuild_rows(chats);
        self.selected = 0;
        self.scroll = 0;
        self.refresh_suggestions();
    }

    fn refresh_suggestions(&mut self) {
        let found = find_suggestions(&self.query, self.cursor);
        let span = found.as_ref().map(|found| (found.start, found.end));
        if span == self.dismissed {
            self.suggestions = None;
            return;
        }
        self.dismissed = None;
        self.suggestions = found;
    }

    fn is_popup_visible(&self, layout: &Layout) -> bool {
        let Some(suggestions) = &self.suggestions else {
            return false;
        };
        find_popup_area(suggestions, &self.query, layout).is_some()
    }

    pub fn handle(&mut self, input: Input, chats: &[Chat], layout: &Layout, home: &Path) -> Action {
        home.clone_into(&mut self.home);
        if let Some(action) = self.handle_actions_input(&input, !chats.is_empty(), layout.h) {
            return action;
        }
        let action = match input {
            Input::Key(key) => {
                let is_popup_open = self.is_popup_visible(layout);
                self.handle_key(key, chats, home, is_popup_open)
            }
            Input::Click { col, row } => {
                self.rename = None;
                self.create_target = None;
                self.handle_click(usize::from(col), usize::from(row), chats, layout, home)
            }
            Input::Wheel(_) if self.is_renaming() || self.is_confirming_create() => Action::None,
            Input::Wheel(step) => self.move_selection(isize::from(step)),
            Input::Resize(..) => Action::Redraw,
        };
        self.scroll = find_first_visible_row(
            self.scroll,
            self.selected,
            layout.list_area().h,
            self.shown_count(),
        );
        action
    }

    fn handle_key(
        &mut self,
        key: KeyEvent,
        chats: &[Chat],
        home: &Path,
        is_popup_open: bool,
    ) -> Action {
        if self.is_confirming_create() {
            return self.handle_create_key(key);
        }
        if self.is_renaming() {
            return self.handle_rename_key(key, chats);
        }
        if is_control_shortcut(&key) {
            return self.handle_shortcut(key.code, chats, is_popup_open);
        }
        if is_popup_open && let Some(action) = self.handle_popup_key(key.code, chats) {
            return action;
        }
        match key.code {
            KeyCode::Char(letter) => self.insert_char(letter, chats),
            KeyCode::Backspace => self.delete_before_cursor(chats),
            KeyCode::Delete => self.delete_at_cursor(chats),
            KeyCode::Left => self.move_cursor_to(self.cursor.saturating_sub(1)),
            KeyCode::Right => self.move_cursor_to(self.cursor + 1),
            KeyCode::Home => self.move_cursor_to(0),
            KeyCode::End => self.move_cursor_to(usize::MAX),
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Down => self.move_selection(1),
            KeyCode::Enter => self.choose_selected(chats, home),
            KeyCode::Tab => self.open_selected_folder(chats),
            KeyCode::Esc if self.is_selecting() => self.stop_selecting(),
            KeyCode::Esc => self.go_back(chats),
            KeyCode::F(1) => Action::OpenStatus,
            _ => Action::None,
        }
    }

    fn handle_popup_key(&mut self, code: KeyCode, chats: &[Chat]) -> Option<Action> {
        match code {
            KeyCode::Up => Some(self.move_suggestion(-1)),
            KeyCode::Down => Some(self.move_suggestion(1)),
            KeyCode::Tab | KeyCode::Enter => Some(self.apply_suggestion(chats)),
            KeyCode::Esc => Some(self.dismiss_suggestions()),
            _ => None,
        }
    }

    fn move_suggestion(&mut self, step: isize) -> Action {
        let Some(suggestions) = &mut self.suggestions else {
            return Action::None;
        };
        let count = suggestions.items.len() as isize;
        suggestions.selected = (suggestions.selected as isize + step).rem_euclid(count) as usize;
        Action::Redraw
    }

    fn apply_suggestion(&mut self, chats: &[Chat]) -> Action {
        let Some(suggestions) = self.suggestions.take() else {
            return Action::None;
        };
        let (query, cursor) = accept_suggestion(&self.query, &suggestions);
        self.query = query;
        self.cursor = cursor;
        self.change_query(chats)
    }

    fn dismiss_suggestions(&mut self) -> Action {
        self.dismissed = self
            .suggestions
            .take()
            .map(|suggestions| (suggestions.start, suggestions.end));
        Action::Redraw
    }

    fn handle_shortcut(&mut self, code: KeyCode, chats: &[Chat], is_popup_open: bool) -> Action {
        let KeyCode::Char(letter) = code else {
            return Action::None;
        };
        match letter.to_ascii_lowercase() {
            'c' => Action::Done(Outcome::Leave),
            'q' => Action::Done(Outcome::Quit),
            'o' => Action::OpenSettings,
            'l' => self.request_intro_replay(),
            'n' => self.toggle_folder_view(chats),
            'r' if is_popup_open => Action::None,
            'r' => self.start_rename(chats),
            'a' => {
                self.has_animations = !self.has_animations;
                Action::Redraw
            }
            other => self
                .handle_organize_shortcut(other, chats)
                .unwrap_or(Action::None),
        }
    }

    fn insert_char(&mut self, letter: char, chats: &[Chat]) -> Action {
        let at = find_byte_at(&self.query, self.cursor);
        self.query.insert(at, letter);
        self.cursor += 1;
        self.change_query(chats)
    }

    fn delete_before_cursor(&mut self, chats: &[Chat]) -> Action {
        if self.cursor == 0 {
            return Action::None;
        }
        self.cursor -= 1;
        self.delete_at_cursor(chats)
    }

    fn delete_at_cursor(&mut self, chats: &[Chat]) -> Action {
        let at = find_byte_at(&self.query, self.cursor);
        if at >= self.query.len() {
            return Action::None;
        }
        self.query.remove(at);
        self.change_query(chats)
    }

    fn move_cursor_to(&mut self, position: usize) -> Action {
        self.cursor = position.min(self.query.chars().count());
        self.refresh_suggestions();
        Action::Redraw
    }

    fn change_query(&mut self, chats: &[Chat]) -> Action {
        self.message = None;
        self.last_click = None;
        self.update_hits(chats);
        Action::Redraw
    }

    fn reset_query(&mut self, chats: &[Chat]) {
        self.query = NAME_TOKEN.to_string();
        self.cursor = NAME_TOKEN.chars().count();
        self.last_click = None;
        self.update_hits(chats);
    }

    fn move_selection(&mut self, step: isize) -> Action {
        let count = self.shown_count();
        if count == 0 {
            return Action::None;
        }
        let moved = (self.selected as isize + step).rem_euclid(count as isize);
        self.selected = moved as usize;
        self.reveal_pages();
        Action::Redraw
    }

    fn choose_selected(&mut self, chats: &[Chat], home: &Path) -> Action {
        if self.is_folder_view {
            return self.choose_folder(home);
        }
        match self.rows.get(self.selected).cloned() {
            Some(ListRow::Group { group_id, .. }) => self.toggle_open_group(&group_id, chats),
            Some(ListRow::Branch { key, .. }) => self.toggle_open_branch(&key, chats),
            Some(ListRow::Chat { .. }) if self.is_selecting() => self.toggle_chat_selection(chats),
            Some(ListRow::Chat { .. }) => match self.find_selected_chat() {
                Some(index) => self.resume_chat(index, chats),
                None => Action::None,
            },
            None => self.start_new_chat(home),
        }
    }

    fn resume_chat(&mut self, index: usize, chats: &[Chat]) -> Action {
        let Some(chat) = chats.get(index) else {
            return Action::None;
        };
        if has_tab_or_line_break(&chat.dir) {
            return self.reject_unsafe_dir(&chat.dir);
        }
        if Path::new(&chat.dir).is_dir() {
            log_event(
                &self.launcher_dir,
                &format!("resume id={}", shorten_id(&chat.id)),
            );
            return Action::Done(Outcome::Resume {
                dir: chat.dir.clone(),
                id: chat.id.clone(),
            });
        }
        self.reset_query(chats);
        self.show_error(format!("folder is gone: {}", chat.dir));
        Action::Redraw
    }

    fn start_new_chat(&mut self, home: &Path) -> Action {
        let typed = strip_scope_tokens(&self.query);
        if typed.is_empty() {
            return Action::None;
        }
        let Some(dir) = resolve_folder(&typed, home) else {
            return self.offer_create_or_reject(&typed, home);
        };
        self.start_chat_in(dir.to_string_lossy().into_owned())
    }

    fn find_popup_rect(&self, layout: &Layout) -> Option<Rect> {
        let suggestions = self.suggestions.as_ref()?;
        find_popup_area(suggestions, &self.query, layout)
    }

    fn click_suggestion(&mut self, popup_row: usize, chats: &[Chat]) -> Action {
        let Some(suggestions) = &mut self.suggestions else {
            return Action::None;
        };
        let Some(index) = popup_row.checked_sub(1) else {
            return Action::None;
        };
        if index >= suggestions.items.len() {
            return Action::None;
        }
        suggestions.selected = index;
        self.apply_suggestion(chats)
    }

    fn handle_click(
        &mut self,
        col: usize,
        row: usize,
        chats: &[Chat],
        layout: &Layout,
        home: &Path,
    ) -> Action {
        if let Some(popup) = self.find_popup_rect(layout)
            && popup.contains(col, row)
        {
            return self.click_suggestion(row - popup.y, chats);
        }
        if let Some(view) = tabs::view_at(layout.tabs, col, row) {
            return self.show_view(view, chats);
        }
        let area = layout.list_area();
        if !area.contains(col, row) {
            return Action::None;
        }
        let first = find_first_visible_row(self.scroll, self.selected, area.h, self.shown_count());
        let index = first + (row - area.y);
        if index >= self.shown_count() {
            return Action::None;
        }
        let now = Instant::now();
        let is_double_click = self.last_click.is_some_and(|(at, clicked)| {
            clicked == index && now.duration_since(at) <= Duration::from_millis(400)
        });
        self.scroll = first;
        self.selected = index;
        self.reveal_pages();
        if is_double_click {
            self.last_click = None;
            return self.choose_selected(chats, home);
        }
        self.last_click = Some((now, index));
        Action::Redraw
    }
}

#[cfg(test)]
mod actions_list_tests;
#[cfg(test)]
mod create_folder_tests;
#[cfg(test)]
mod directory_tests;
#[cfg(test)]
mod folder_tests;
#[cfg(test)]
mod footer_tests;
#[cfg(test)]
mod intro_replay_tests;
#[cfg(test)]
mod organize_keys_tests;
#[cfg(test)]
mod protocol_dir_tests;
#[cfg(test)]
mod rename_tests;
#[cfg(test)]
mod rows_tests;
#[cfg(test)]
mod selection_mode_tests;
#[cfg(test)]
mod tabs_tests;

#[cfg(test)]
mod tests;
