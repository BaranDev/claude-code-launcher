use super::rows::ListRow;
use super::{Action, Picker};
use crate::features::actions::{ActionGroup, ActionItem, ActionsStep, list_bar_items};
use crate::features::actions_box::place_actions_box;
use crate::features::panel::PlacedBox;
use crate::search::scopes::SCOPES;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::Input;

fn bar(key: &str, label: &str) -> ActionItem {
    ActionItem::on_bar(key, label)
}

fn item(key: &str, label: &str) -> ActionItem {
    ActionItem::new(key, label)
}

fn screen_help_group() -> ActionGroup {
    ActionGroup::new("Screen", vec![bar("ctrl+k", "actions")])
}

fn create_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new("Create", vec![bar("enter", "create"), bar("esc", "cancel")]),
        screen_help_group(),
    ]
}

fn rename_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Rename",
            vec![
                bar("enter", "save"),
                bar("esc", "cancel"),
                item("←→", "move cursor"),
                item("ctrl+c", "close"),
            ],
        ),
        screen_help_group(),
    ]
}

fn move_group() -> ActionGroup {
    ActionGroup::new(
        "Move",
        vec![item("↑↓ wheel", "move"), item("type", "filter")],
    )
}

fn search_group() -> ActionGroup {
    let items = SCOPES
        .iter()
        .map(|scope| item(scope.token, scope.label))
        .collect();
    ActionGroup::new("Search", items)
}

fn animations_item(has_animations: bool) -> ActionItem {
    match has_animations {
        true => item("ctrl+a", "animations on"),
        false => item("ctrl+a", "animations off"),
    }
}

fn folder_actions(has_chats: bool) -> Vec<ActionGroup> {
    let leave = match has_chats {
        true => "back",
        false => "shell",
    };
    vec![
        move_group(),
        ActionGroup::new(
            "Folder",
            vec![
                bar("enter", "new chat here"),
                bar("tab", "open folder"),
                bar("esc", leave),
            ],
        ),
        ActionGroup::new(
            "Screen",
            vec![item("ctrl+q", "close"), bar("ctrl+k", "actions")],
        ),
    ]
}

fn start_actions(has_animations: bool) -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Start",
            vec![bar("ctrl+n", "new chat"), bar("ctrl+o", "settings")],
        ),
        ActionGroup::new(
            "Screen",
            vec![
                animations_item(has_animations),
                item("F1", "status"),
                item("ctrl+q", "close"),
                bar("ctrl+k", "actions"),
                bar("esc", "shell"),
            ],
        ),
    ]
}

fn open_or_close(is_open: bool) -> &'static str {
    match is_open {
        true => "close",
        false => "open",
    }
}

fn row_items_of_chat(is_marked: bool) -> Vec<ActionItem> {
    let group_item = match is_marked {
        true => bar("ctrl+g", "group"),
        false => item("ctrl+g", "group"),
    };
    vec![
        bar("enter", "resume"),
        bar("ctrl+f", "favorite"),
        group_item,
        item("ctrl+r", "rename"),
        item("ctrl+s", "mark"),
    ]
}

fn row_items_of_group(is_open: bool, is_marked: bool) -> Vec<ActionItem> {
    let mut items = vec![
        bar("enter", open_or_close(is_open)),
        bar("ctrl+r", "rename"),
        bar("ctrl+x", "ungroup"),
        bar("ctrl+f", "favorite"),
    ];
    if is_marked {
        items.push(bar("ctrl+g", "group"));
    }
    items
}

fn chats_actions(picker: &Picker, row: &ListRow) -> Vec<ActionGroup> {
    let is_marked = !picker.marked.is_empty();
    let (row_items, is_chat) = match row {
        ListRow::Group { is_open, .. } => (row_items_of_group(*is_open, is_marked), false),
        _ => (row_items_of_chat(is_marked), true),
    };
    let (new_chat, settings) = match is_chat {
        true => (bar("ctrl+n", "new chat"), bar("ctrl+o", "settings")),
        false => (item("ctrl+n", "new chat"), item("ctrl+o", "settings")),
    };
    vec![
        move_group(),
        ActionGroup::new("Selected", row_items),
        ActionGroup::new(
            "Screen",
            vec![
                item("ctrl+d", "by folder"),
                animations_item(picker.has_animations),
                item("F1", "status"),
                item("ctrl+q", "close"),
                new_chat,
                settings,
                bar("ctrl+k", "actions"),
                bar("esc", "shell"),
            ],
        ),
        search_group(),
    ]
}

fn enter_label_of_branch(row: &ListRow) -> &'static str {
    match row {
        ListRow::Branch { is_open, .. } => open_or_close(*is_open),
        _ => "resume",
    }
}

fn directory_actions(picker: &Picker, row: &ListRow) -> Vec<ActionGroup> {
    vec![
        move_group(),
        ActionGroup::new("Selected", vec![bar("enter", enter_label_of_branch(row))]),
        ActionGroup::new(
            "Screen",
            vec![
                item("ctrl+n", "new chat"),
                item("ctrl+o", "settings"),
                animations_item(picker.has_animations),
                item("F1", "status"),
                item("ctrl+q", "close"),
                bar("ctrl+d", "chats"),
                bar("ctrl+k", "actions"),
                bar("esc", "shell"),
            ],
        ),
        search_group(),
    ]
}

pub(super) fn list_picker_actions(picker: &Picker, has_chats: bool) -> Vec<ActionGroup> {
    if picker.is_confirming_create() {
        return create_actions();
    }
    if picker.is_renaming() {
        return rename_actions();
    }
    if picker.is_folder_view {
        return folder_actions(has_chats);
    }
    match (has_chats, picker.rows.get(picker.selected)) {
        (false, _) | (true, None) => start_actions(picker.has_animations),
        (true, Some(row)) if picker.is_directory_view() => directory_actions(picker, row),
        (true, Some(row)) => chats_actions(picker, row),
    }
}

pub(super) fn bar_items(picker: &Picker, has_chats: bool) -> Vec<ActionItem> {
    list_bar_items(&list_picker_actions(picker, has_chats))
}

impl Picker {
    pub fn is_actions_open(&self) -> bool {
        self.actions.is_open()
    }

    pub(super) fn handle_actions_input(
        &mut self,
        input: &Input,
        has_chats: bool,
        screen_rows: usize,
    ) -> Option<Action> {
        let groups = list_picker_actions(self, has_chats);
        let step = self.actions.take_input(input, &groups, screen_rows)?;
        Some(match step {
            ActionsStep::Stay => Action::None,
            ActionsStep::Redraw => Action::Redraw,
        })
    }

    pub fn place_actions(
        &self,
        has_chats: bool,
        size: (usize, usize),
        colors: &Colors,
        painter: &Painter,
    ) -> Option<PlacedBox> {
        if !self.actions.is_open() {
            return None;
        }
        let groups = list_picker_actions(self, has_chats);
        Some(place_actions_box(
            &groups,
            self.actions.scroll(),
            size,
            colors,
            painter,
        ))
    }
}
