pub mod actions_box;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::panel::count_window_rows;
use crate::term::clicks::parse_key;
use crate::term::input::{Input, press_next};

const PAGE_STEP: isize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionItem {
    pub key: String,
    pub label: String,
    pub is_on_bar: bool,
}

impl ActionItem {
    pub fn new(key: &str, label: &str) -> ActionItem {
        ActionItem {
            key: key.to_string(),
            label: label.to_string(),
            is_on_bar: false,
        }
    }

    pub fn on_bar(key: &str, label: &str) -> ActionItem {
        ActionItem {
            is_on_bar: true,
            ..ActionItem::new(key, label)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionGroup {
    pub title: String,
    pub items: Vec<ActionItem>,
}

impl ActionGroup {
    pub fn new(title: &str, items: Vec<ActionItem>) -> ActionGroup {
        ActionGroup {
            title: title.to_string(),
            items,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionsStep {
    Stay,
    Redraw,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionsBox {
    is_open: bool,
    scroll: usize,
}

pub fn is_actions_key(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
        && matches!(key.code, KeyCode::Char('k' | 'K'))
}

pub fn list_bar_items(groups: &[ActionGroup]) -> Vec<ActionItem> {
    groups
        .iter()
        .flat_map(|group| group.items.iter())
        .filter(|item| item.is_on_bar)
        .cloned()
        .collect()
}

pub fn describe_bar(items: &[ActionItem]) -> String {
    items
        .iter()
        .map(|item| format!("{} {}", item.key, item.label))
        .collect::<Vec<_>>()
        .join("   ")
}

pub fn count_action_lines(groups: &[ActionGroup]) -> usize {
    let items: usize = groups.iter().map(|group| group.items.len()).sum();
    let titles = groups.len();
    let gaps = titles.saturating_sub(1);
    items + titles + gaps
}

fn is_listed(key: &KeyEvent, groups: &[ActionGroup]) -> bool {
    let is_same = |known: KeyEvent| {
        let control = KeyModifiers::CONTROL;
        let has_same_letter = match (known.code, key.code) {
            (KeyCode::Char(known), KeyCode::Char(typed)) => known.eq_ignore_ascii_case(&typed),
            (known, typed) => known == typed,
        };
        has_same_letter && known.modifiers.contains(control) == key.modifiers.contains(control)
    };
    let mut items = groups.iter().flat_map(|group| &group.items);
    items.any(|item| parse_key(&item.key).is_some_and(is_same))
}

fn max_scroll_for(groups: &[ActionGroup], screen_rows: usize) -> usize {
    let about_rows = 2;
    (count_action_lines(groups) + about_rows).saturating_sub(count_window_rows(screen_rows))
}

impl ActionsBox {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn take_input(
        &mut self,
        input: &Input,
        groups: &[ActionGroup],
        screen_rows: usize,
    ) -> Option<ActionsStep> {
        if !self.is_open {
            return self.open_on_input(input);
        }
        match input {
            Input::Key(key) => Some(self.handle_key(key, groups, screen_rows)),
            Input::Wheel(step) => Some(self.scroll_by(isize::from(*step), groups, screen_rows)),
            Input::Resize(..) => Some(self.close_box()),
            Input::Click { .. } => Some(ActionsStep::Stay),
        }
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.scroll = 0;
    }

    fn open_on_input(&mut self, input: &Input) -> Option<ActionsStep> {
        match input {
            Input::Key(key) if is_actions_key(key) => {
                self.is_open = true;
                self.scroll = 0;
                Some(ActionsStep::Redraw)
            }
            _ => None,
        }
    }

    fn handle_key(
        &mut self,
        key: &KeyEvent,
        groups: &[ActionGroup],
        screen_rows: usize,
    ) -> ActionsStep {
        if is_actions_key(key) || key.code == KeyCode::Esc {
            return self.close_box();
        }
        match key.code {
            KeyCode::Up => self.scroll_by(-1, groups, screen_rows),
            KeyCode::Down => self.scroll_by(1, groups, screen_rows),
            KeyCode::PageUp => self.scroll_by(-PAGE_STEP, groups, screen_rows),
            KeyCode::PageDown => self.scroll_by(PAGE_STEP, groups, screen_rows),
            _ if is_listed(key, groups) => {
                press_next(*key);
                self.close_box()
            }
            _ => ActionsStep::Stay,
        }
    }

    fn close_box(&mut self) -> ActionsStep {
        self.is_open = false;
        self.scroll = 0;
        ActionsStep::Redraw
    }

    fn scroll_by(
        &mut self,
        step: isize,
        groups: &[ActionGroup],
        screen_rows: usize,
    ) -> ActionsStep {
        let furthest = max_scroll_for(groups, screen_rows);
        let moved = self.scroll.saturating_add_signed(step).min(furthest);
        if moved == self.scroll {
            return ActionsStep::Stay;
        }
        self.scroll = moved;
        ActionsStep::Redraw
    }
}

#[cfg(test)]
mod screens_tests;
#[cfg(test)]
mod tests;
