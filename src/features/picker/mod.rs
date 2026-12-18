mod complete;
mod folder_rows;
mod folder_view;
pub mod folders;
mod header;
mod layout;
mod render;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::status::{StatusContext, run_status};
use crate::chats::Chat;
use crate::scene::ImageSet;
use crate::search::scopes::find_scope;
use crate::search::{Hit, Searcher, parse_query};
use crate::skin::{Skin, SkinIssue};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Caps, ColorMode, Painter};

pub use crate::ui::Rect;
pub use complete::Suggestions;
use complete::{accept_suggestion, find_byte_at, find_popup_area, find_suggestions};
use folders::FolderList;
pub use header::header_lines;
use layout::find_first_visible_row;

use super::{Feature, Support};
pub use layout::{Layout, Mode, layout_for};
pub use render::render_picker;

const NAME_TOKEN: &str = "@name ";
const FOLDER_TOKEN: &str = "@folder ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Resume { dir: String, id: String },
    NewChat { dir: String },
    SwitchSkin(String),
    Leave,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Done(Outcome),
    OpenStatus,
}

pub struct Picker {
    pub query: String,
    pub cursor: usize,
    pub selected: usize,
    pub scroll: usize,
    pub hits: Vec<Hit>,
    pub message: Option<String>,
    pub last_click: Option<(Instant, usize)>,
    pub has_animations: bool,
    pub suggestions: Option<Suggestions>,
    pub folders: FolderList,
    pub is_folder_view: bool,
    home: PathBuf,
    dismissed: Option<(usize, usize)>,
    searcher: Searcher,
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

fn is_control_shortcut(key: &KeyEvent) -> bool {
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
            last_click: None,
            has_animations: true,
            suggestions: None,
            folders: FolderList::new(),
            is_folder_view: false,
            home: PathBuf::new(),
            dismissed: None,
            searcher: Searcher::new(),
        }
    }

    pub fn update_hits(&mut self, chats: &[Chat]) {
        let query = parse_query(&self.query);
        self.is_folder_view = query.folders;
        self.hits = match query.folders {
            true => self.search_folders(chats),
            false => self.searcher.search(chats, &query),
        };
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
        let action = match input {
            Input::Key(key) => {
                let is_popup_open = self.is_popup_visible(layout);
                self.handle_key(key, chats, home, is_popup_open)
            }
            Input::Click { col, row } => {
                self.handle_click(usize::from(col), usize::from(row), chats, layout, home)
            }
            Input::Wheel(step) => self.move_selection(isize::from(step)),
            Input::Resize(..) => Action::Redraw,
        };
        self.scroll = find_first_visible_row(
            self.scroll,
            self.selected,
            layout.list_area().h,
            self.hits.len(),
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
        if is_control_shortcut(&key) {
            return self.handle_shortcut(key.code, chats);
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

    fn handle_shortcut(&mut self, code: KeyCode, chats: &[Chat]) -> Action {
        let KeyCode::Char(letter) = code else {
            return Action::None;
        };
        match letter.to_ascii_lowercase() {
            'c' => Action::Done(Outcome::Leave),
            'o' => Action::OpenStatus,
            'n' => self.toggle_folder_view(chats),
            'a' => {
                self.has_animations = !self.has_animations;
                Action::Redraw
            }
            _ => Action::None,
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
        self.update_hits(chats);
    }

    fn move_selection(&mut self, step: isize) -> Action {
        let count = self.hits.len();
        if count == 0 {
            return Action::None;
        }
        let moved = (self.selected as isize + step).rem_euclid(count as isize);
        self.selected = moved as usize;
        Action::Redraw
    }

    fn choose_selected(&mut self, chats: &[Chat], home: &Path) -> Action {
        if self.is_folder_view {
            return self.choose_folder(home);
        }
        match self.hits.get(self.selected) {
            Some(hit) => self.resume_chat(hit.index, chats),
            None => self.start_new_chat(home),
        }
    }

    fn resume_chat(&mut self, index: usize, chats: &[Chat]) -> Action {
        let Some(chat) = chats.get(index) else {
            return Action::None;
        };
        if Path::new(&chat.dir).is_dir() {
            return Action::Done(Outcome::Resume {
                dir: chat.dir.clone(),
                id: chat.id.clone(),
            });
        }
        self.reset_query(chats);
        self.message = Some(format!("folder is gone: {}", chat.dir));
        Action::Redraw
    }

    fn start_new_chat(&mut self, home: &Path) -> Action {
        let typed = strip_scope_tokens(&self.query);
        if typed.is_empty() {
            return Action::None;
        }
        let Some(dir) = resolve_folder(&typed, home) else {
            self.message = Some(format!("no chat or folder matches \"{typed}\""));
            return Action::Redraw;
        };
        Action::Done(Outcome::NewChat {
            dir: dir.to_string_lossy().into_owned(),
        })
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
        let area = layout.list_area();
        if !area.contains(col, row) {
            return Action::None;
        }
        let first = find_first_visible_row(self.scroll, self.selected, area.h, self.hits.len());
        let index = first + (row - area.y);
        if index >= self.hits.len() {
            return Action::None;
        }
        let now = Instant::now();
        let is_double_click = self.last_click.is_some_and(|(at, clicked)| {
            clicked == index && now.duration_since(at) <= Duration::from_millis(400)
        });
        self.scroll = first;
        self.selected = index;
        if is_double_click {
            self.last_click = None;
            return self.choose_selected(chats, home);
        }
        self.last_click = Some((now, index));
        Action::Redraw
    }
}

pub(super) fn expand_home(typed: &str, home: &Path) -> PathBuf {
    if typed == "~" {
        return home.to_path_buf();
    }
    match typed
        .strip_prefix("~/")
        .or_else(|| typed.strip_prefix("~\\"))
    {
        Some(rest) => home.join(rest),
        None => PathBuf::from(typed),
    }
}

pub fn resolve_folder(input: &str, home: &Path) -> Option<PathBuf> {
    let typed = input.trim().trim_matches(['"', '\'']).trim();
    if typed.is_empty() {
        return None;
    }
    let folder = std::path::absolute(expand_home(typed, home)).ok()?;
    folder.is_dir().then_some(folder)
}

pub fn load_header_images(
    skin: &Skin,
    mode: ColorMode,
    cache_dir: &Path,
) -> (ImageSet, Vec<SkinIssue>) {
    ImageSet::load_for_header(skin, mode, 34, 8, cache_dir)
}

fn compute_layout(picker: &Picker, size: (usize, usize), has_chats: bool) -> Layout {
    let layout = layout_for(size.0, size.1, has_chats);
    match picker.message {
        Some(_) => layout.with_message_row(),
        None => layout,
    }
}

pub fn run_picker(
    session: &mut Session,
    chats: &[Chat],
    skin: &Skin,
    images: &ImageSet,
    animations: &mut bool,
    name: &str,
    status: &StatusContext,
) -> Outcome {
    let painter = Painter::new(session.caps.colors, session.caps.unicode);
    let home = std::env::home_dir().unwrap_or_default();
    let now = jiff::Zoned::now();
    let has_chats = !chats.is_empty();
    let mut picker = Picker::new();
    picker.has_animations = *animations;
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
        let layout = compute_layout(&picker, size, has_chats);
        if needs_draw {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.draw_rows(&rows, 0);
            needs_draw = false;
        }
        let Some(input) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let action = picker.handle(input, chats, &layout, &home);
        *animations = picker.has_animations;
        match action {
            Action::Done(outcome) => return outcome,
            Action::Redraw => needs_draw = true,
            Action::OpenStatus => {
                let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
                let result = run_status(session, &rows, skin, status, *animations);
                *animations = result.animations;
                picker.has_animations = result.animations;
                session.clear();
                needs_draw = true;
                if let Some(skin_name) = result.skin_changed {
                    return Outcome::SwitchSkin(skin_name);
                }
            }
            Action::None => {}
        }
    }
}

#[cfg(test)]
mod folder_tests;
#[cfg(test)]
mod tests;
