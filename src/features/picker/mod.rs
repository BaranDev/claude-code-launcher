mod actions_list;
mod complete;
mod create_folder;
mod delete_chat;
mod deleted_view;
mod directory;
mod folder_rows;
mod folder_view;
pub mod folders;
mod footer;
mod header;
mod home_tabs;
mod home_tools;
mod intro_replay;
mod layout;
mod limits_line;
mod manager_details;
mod manager_header;
mod manager_rows;
mod manager_view;
mod message;
mod moved_folder;
mod organize_keys;
mod panels;
mod paths;
mod protocol_dir;
mod query_window;
mod rename;
mod render;
mod render_rows;
mod row_notes;
mod row_state;
mod rows;
mod run;
mod saved_tabs;
mod selection_mode;
mod suggestion_keys;
mod tabs;
mod update_steps;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::chats::Chat;
use crate::chats::total_size::TotalSize;
use crate::features::actions::ActionsBox;
use crate::features::popups::PopupKind;
use crate::log::{log_event, shorten_id};
use crate::organize::{Organization, TabSets};
use crate::search::scopes::find_scope;
use crate::search::{Hit, Searcher, parse_query};
use crate::settings::PAGE_SIZES;
use crate::term::Caps;
use crate::term::input::Input;
use crate::text::has_tab_or_line_break;

pub use crate::ui::Rect;
pub use complete::Suggestions;
use complete::find_byte_at;
pub use create_folder::create_folder;
use folders::{FolderList, starts_like_path};
pub use header::{header_lines, header_lines_with_limits};
use layout::find_first_visible_row;
pub use paths::{FolderTarget, find_folder_target, resolve_folder};
use rows::ListRow;

use super::{Feature, Support};
use directory::PickerView;
pub use layout::{Layout, Mode, layout_for};
pub use limits_line::LimitsView;
use rename::RenameState;
pub use render::render_picker;
pub use run::{load_header_images, run_picker};
use saved_tabs::RemoveTarget;

const NAME_TOKEN: &str = "@name ";
const FOLDER_TOKEN: &str = "@folder ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Resume {
        dir: String,
        id: String,
    },
    NewChat {
        dir: String,
    },
    Fork {
        dir: String,
        id: String,
    },
    Worktree {
        dir: String,
    },
    Attach {
        dir: String,
        id: String,
        background_id: String,
    },
    SwitchSkin(String),
    SkinChat,
    Update {
        latest: String,
    },
    Restart,
    InProfile {
        dir: PathBuf,
        next: Option<Box<Outcome>>,
    },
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
    OpenDeleted,
    OpenTools,
    SaveTabs,
    OpenTabSet(String),
    SearchInside(String),
    AskNewFolder(usize),
    ReplayIntro,
}

pub struct Picker {
    pub query: String,
    pub cursor: usize,
    pub selected: usize,
    pub scroll: usize,
    pub hits: Vec<Hit>,
    pub message: Option<String>,
    pub message_kind: PopupKind,
    pub is_message_lasting: bool,
    pub last_click: Option<(Instant, usize)>,
    pub has_animations: bool,
    pub has_tools: bool,
    pub has_saved_tabs: bool,
    pub should_stay_home: bool,
    pub total_size: TotalSize,
    pub suggestions: Option<Suggestions>,
    pub folders: FolderList,
    pub is_folder_view: bool,
    pub is_deleted_view: bool,
    pub is_manager: bool,
    pub opened_at: Instant,
    pub launcher_dir: PathBuf,
    pub organization: Organization,
    pub tab_sets: TabSets,
    pub page_size: usize,
    pub live_notes: BTreeMap<String, String>,
    rows: Vec<ListRow>,
    open_groups: BTreeSet<String>,
    open_branches: BTreeSet<String>,
    view: PickerView,
    marked: BTreeSet<String>,
    selecting: bool,
    shown_rows: usize,
    rename: Option<RenameState>,
    create_target: Option<PathBuf>,
    delete_target: Option<RemoveTarget>,
    removed_chat: Option<usize>,
    restorable: BTreeSet<usize>,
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
            Mode::Framed | Mode::Open => Support::Full,
        }
    }
}

pub(super) fn is_control_shortcut(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT)
}

impl Picker {
    pub(super) fn measure_chats(&self) {
        let claude_dir = self.launcher_dir.parent().unwrap_or(&self.launcher_dir);
        self.total_size.measure(claude_dir);
    }
}

fn is_stay_home_key(key: &KeyEvent) -> bool {
    is_control_shortcut(key) && matches!(key.code, KeyCode::Enter | KeyCode::Char('j'))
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
            message_kind: PopupKind::Problem,
            is_message_lasting: false,
            last_click: None,
            has_animations: true,
            has_tools: true,
            has_saved_tabs: false,
            should_stay_home: false,
            total_size: TotalSize::default(),
            suggestions: None,
            folders: FolderList::new(),
            is_folder_view: false,
            is_deleted_view: false,
            is_manager: false,
            opened_at: Instant::now(),
            launcher_dir: PathBuf::new(),
            organization: Organization::default(),
            tab_sets: TabSets::default(),
            page_size: PAGE_SIZES[0],
            live_notes: BTreeMap::new(),
            rows: Vec::new(),
            open_groups: BTreeSet::new(),
            open_branches: BTreeSet::new(),
            view: PickerView::Chats,
            marked: BTreeSet::new(),
            selecting: false,
            shown_rows: PAGE_SIZES[0],
            rename: None,
            create_target: None,
            delete_target: None,
            removed_chat: None,
            restorable: BTreeSet::new(),
            saved_title: None,
            home: PathBuf::new(),
            dismissed: None,
            searcher: Searcher::new(),
            actions: ActionsBox::default(),
        }
    }

    pub fn update_hits(&mut self, chats: &[Chat]) {
        let query = parse_query(&self.query);
        let is_path = starts_like_path(&strip_scope_tokens(&self.query));
        self.is_folder_view = query.folders || is_path && !self.is_deleted_view;
        self.hits = match self.is_folder_view {
            true => self.search_folders(chats),
            false => self.searcher.search(chats, &query),
        };
        self.shown_rows = self.page_size;
        self.rebuild_rows(chats);
        self.selected = 0;
        self.scroll = 0;
        self.refresh_suggestions();
    }

    pub fn handle(&mut self, input: Input, chats: &[Chat], layout: &Layout, home: &Path) -> Action {
        home.clone_into(&mut self.home);
        if let Some(action) = self.handle_actions_input(&input, !chats.is_empty(), layout.h) {
            return action;
        }
        self.should_stay_home =
            self.has_saved_tabs && matches!(&input, Input::Key(key) if is_stay_home_key(key));
        let action = match input {
            Input::Key(key) => {
                let is_popup_open = self.is_popup_visible(layout);
                let key = match self.should_stay_home {
                    true => KeyEvent::from(KeyCode::Enter),
                    false => key,
                };
                self.handle_key(key, chats, home, is_popup_open)
            }
            Input::Click { col, row } => {
                let had_question = self.drop_questions();
                match self.handle_click(usize::from(col), usize::from(row), chats, layout, home) {
                    Action::None if had_question => Action::Redraw,
                    action => action,
                }
            }
            Input::Wheel(_) if self.is_renaming() || self.is_asking() => Action::None,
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

    fn is_asking(&self) -> bool {
        self.is_confirming_create() || self.is_confirming_delete()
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
        if self.is_confirming_delete() {
            return self.handle_delete_key(key, chats);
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
            KeyCode::Esc if self.is_deleted_view => Action::OpenDeleted,
            KeyCode::Esc if self.is_selecting() => self.stop_selecting(),
            KeyCode::Esc => self.go_back(chats),
            KeyCode::F(1) => Action::OpenStatus,
            _ => Action::None,
        }
    }

    fn handle_shortcut(&mut self, code: KeyCode, chats: &[Chat], is_popup_open: bool) -> Action {
        let KeyCode::Char(letter) = code else {
            return Action::None;
        };
        match letter.to_ascii_lowercase() {
            'c' => Action::Done(Outcome::Leave),
            'q' => Action::Done(Outcome::Quit),
            't' => Action::OpenDeleted,
            _ if self.is_deleted_view => Action::None,
            'o' => Action::OpenSettings,
            'e' if self.has_tools => Action::OpenTools,
            's' if self.has_saved_tabs => Action::SaveTabs,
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
        if self.cursor <= self.count_hidden_letters() {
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
        let first = self.count_hidden_letters();
        self.cursor = position.clamp(first, self.query.chars().count());
        self.refresh_suggestions();
        Action::Redraw
    }

    fn change_query(&mut self, chats: &[Chat]) -> Action {
        self.message = None;
        self.last_click = None;
        self.update_hits(chats);
        Action::Redraw
    }

    pub(super) fn reset_query(&mut self, chats: &[Chat]) {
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
        if self.is_deleted_view {
            return self.choose_deleted_chat(chats);
        }
        if self.is_folder_view {
            return self.choose_folder(home);
        }
        match self.rows.get(self.selected).cloned() {
            Some(ListRow::Group { group_id, .. }) => self.toggle_open_group(&group_id, chats),
            Some(ListRow::Branch { key, .. }) => self.toggle_open_branch(&key, chats),
            Some(ListRow::TabSet { name }) => Action::OpenTabSet(name),
            Some(ListRow::Chat { .. }) if self.is_selecting() => self.toggle_chat_selection(chats),
            Some(ListRow::Chat { .. }) => match self.find_selected_chat() {
                Some(index) => self.resume_chat(index, chats),
                None => Action::None,
            },
            None if self.is_manager && self.has_typed_words() => {
                Action::SearchInside(strip_scope_tokens(&self.query))
            }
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
        Action::AskNewFolder(index)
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
mod manager_tests;
#[cfg(test)]
mod organize_keys_tests;
#[cfg(test)]
mod protection_tests;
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
