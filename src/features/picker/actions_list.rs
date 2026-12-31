use super::rows::ListRow;
use super::{Action, Picker};
use crate::features::actions::actions_box::place_actions_box;
use crate::features::actions::{ActionGroup, ActionItem, ActionsStep, list_bar_items};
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

fn delete_actions(picker: &Picker) -> Vec<ActionGroup> {
    let (title, enter) = match picker.is_saved_view() {
        true => ("Remove", "remove"),
        false => ("Delete", "delete"),
    };
    vec![
        ActionGroup::new(title, vec![bar("enter", enter), bar("esc", "keep")]),
        screen_help_group(),
    ]
}

fn deleted_view_actions(picker: &Picker) -> Vec<ActionGroup> {
    let enter = match picker.is_selected_restorable() {
        true => "restore",
        false => "new chat in this folder",
    };
    vec![
        move_group(),
        ActionGroup::new("Selected", vec![bar("enter", enter)]),
        ActionGroup::new(
            "Screen",
            vec![
                bar("esc", "back to your chats"),
                item("ctrl+q", "close"),
                bar("ctrl+k", "actions"),
            ],
        ),
        search_group(),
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
                item("ctrl+enter", "new chat here"),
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
                item("ctrl+t", "deleted chats"),
                bar("ctrl+e", "search all"),
                item("ctrl+l", "replay intro"),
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

fn row_items_of_chat() -> Vec<ActionItem> {
    vec![
        bar("enter", "resume"),
        item("ctrl+enter", "resume"),
        bar("ctrl+f", "favorite"),
        bar("ctrl+g", "group"),
        item("ctrl+r", "rename"),
        bar("ctrl+e", "chat tools"),
        item("ctrl+x", "delete"),
    ]
}

fn row_items_of_group(is_open: bool) -> Vec<ActionItem> {
    vec![
        bar("enter", open_or_close(is_open)),
        bar("ctrl+r", "rename"),
        bar("ctrl+x", "ungroup"),
        bar("ctrl+f", "favorite"),
        item("ctrl+g", "group"),
    ]
}

fn selection_actions(picker: &Picker) -> Vec<ActionGroup> {
    let group_label = match picker.marked.len() {
        0 => "group".to_string(),
        count => format!("group {count}"),
    };
    vec![
        move_group(),
        ActionGroup::new(
            "Select",
            vec![
                bar("enter", "select"),
                bar("ctrl+g", &group_label),
                bar("esc", "cancel"),
            ],
        ),
        screen_help_group(),
    ]
}

fn chats_actions(picker: &Picker, row: &ListRow) -> Vec<ActionGroup> {
    let (row_items, is_chat) = match row {
        ListRow::Group { is_open, .. } => (row_items_of_group(*is_open), false),
        _ => (row_items_of_chat(), true),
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
                bar("ctrl+d", "folder view"),
                item("ctrl+s", "save tabs"),
                animations_item(picker.has_animations),
                item("ctrl+t", "deleted chats"),
                item("ctrl+l", "replay intro"),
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

fn tab_set_actions(picker: &Picker, has_set: bool) -> Vec<ActionGroup> {
    let selected = match has_set {
        true => vec![
            bar("enter", "open all"),
            item("ctrl+enter", "open all"),
            bar("ctrl+r", "rename"),
            bar("ctrl+x", "remove"),
        ],
        false => Vec::new(),
    };
    vec![
        move_group(),
        ActionGroup::new("Selected", selected),
        ActionGroup::new(
            "Screen",
            vec![
                bar("ctrl+s", "save tabs"),
                item("ctrl+n", "new chat"),
                item("ctrl+e", "search all"),
                item("ctrl+o", "settings"),
                animations_item(picker.has_animations),
                item("ctrl+t", "deleted chats"),
                item("ctrl+l", "replay intro"),
                item("F1", "status"),
                item("ctrl+q", "close"),
                bar("ctrl+d", "all chats"),
                bar("ctrl+k", "actions"),
                bar("esc", "shell"),
            ],
        ),
    ]
}

fn enter_label_of_branch(row: &ListRow) -> &'static str {
    match row {
        ListRow::Branch { is_open, .. } => open_or_close(*is_open),
        _ => "resume",
    }
}

fn directory_row_items(row: &ListRow) -> Vec<ActionItem> {
    let mut items = vec![bar("enter", enter_label_of_branch(row))];
    let is_chat = !matches!(row, ListRow::Branch { .. });
    items.extend(is_chat.then(|| item("ctrl+enter", "resume")));
    items
}

fn directory_actions(picker: &Picker, row: &ListRow) -> Vec<ActionGroup> {
    let next_view = match picker.has_saved_tabs {
        true => "saved tabs",
        false => "all chats",
    };
    vec![
        move_group(),
        ActionGroup::new("Selected", directory_row_items(row)),
        ActionGroup::new(
            "Screen",
            vec![
                item("ctrl+n", "new chat"),
                item("ctrl+o", "settings"),
                animations_item(picker.has_animations),
                item("ctrl+t", "deleted chats"),
                item("ctrl+l", "replay intro"),
                item("F1", "status"),
                item("ctrl+q", "close"),
                item("ctrl+s", "save tabs"),
                bar("ctrl+d", next_view),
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
    if picker.is_confirming_delete() {
        return delete_actions(picker);
    }
    if picker.is_renaming() {
        return rename_actions();
    }
    if picker.is_deleted_view {
        return deleted_view_actions(picker);
    }
    if picker.is_selecting() {
        return selection_actions(picker);
    }
    let mut groups = match (has_chats, picker.rows.get(picker.selected)) {
        _ if picker.is_folder_view => folder_actions(has_chats),
        (true, row) if picker.is_saved_view() => tab_set_actions(picker, row.is_some()),
        (false, _) | (true, None) => start_actions(picker.has_animations),
        (true, Some(row)) if picker.is_directory_view() => directory_actions(picker, row),
        (true, Some(row)) => chats_actions(picker, row),
    };
    let is_available = |item: &ActionItem| match item.key.as_str() {
        "ctrl+e" => picker.has_tools,
        "ctrl+s" | "ctrl+enter" => picker.has_saved_tabs,
        _ => true,
    };
    for group in &mut groups {
        group.items.retain(is_available);
    }
    groups.retain(|group| !group.items.is_empty());
    groups
}

fn name_plainly(item: ActionItem) -> ActionItem {
    let label = match (item.key.as_str(), item.label.as_str()) {
        ("enter", "resume") => "open the chat",
        ("enter", "open") => "show the chats inside",
        ("enter", "open all") => "open all its chats in tabs",
        ("enter", "close") => "hide the chats inside",
        ("ctrl+enter", _) => "open in a tab and stay here",
        ("ctrl+f", _) => "add to favorites, or remove",
        ("ctrl+g", "group") => "make a group",
        ("ctrl+r", _) => "rename it",
        ("ctrl+e", "search all") => "find a word in any chat, also in answers",
        ("ctrl+e", _) => "read, undo, transfer and more",
        ("ctrl+x", "delete") => "delete it, you can bring it back for 30 days",
        ("ctrl+x", "remove") => "remove it, its chats stay",
        ("ctrl+x", _) => "take the group apart, the chats stay",
        ("ctrl+s", _) => "save the open tabs, to open them all again later",
        ("ctrl+d", "folder view") => "show the chats by folder",
        ("ctrl+d", "saved tabs") => "show your saved tabs",
        ("ctrl+d", _) => "show the newest chats first",
        ("ctrl+a", _) => "turn animations on or off",
        ("ctrl+t", _) => "see deleted chats",
        ("ctrl+l", _) => "play the intro again",
        ("ctrl+n", _) => "start a new chat",
        ("ctrl+o", _) => "settings, accounts, skills, transfer",
        ("ctrl+q", _) => "close the launcher and its tab",
        ("ctrl+k", _) => "open or close this list",
        ("F1", _) => "check this computer",
        ("esc", "shell") => "close the launcher",
        ("type", _) => "find a chat by its name",
        ("@name", _) => "find in chat names",
        ("@prompt", _) => "find in what you wrote",
        ("@folder", _) => "find a folder for a new chat",
        _ => return item,
    };
    ActionItem {
        label: label.to_string(),
        ..item
    }
}

fn name_groups_plainly(groups: &mut [ActionGroup]) {
    for group in groups {
        let title = match group.title.as_str() {
            "Selected" => "The selected one",
            "Screen" => "Everything else",
            other => other,
        };
        group.title = title.to_string();
        let items = std::mem::take(&mut group.items);
        group.items = items.into_iter().map(name_plainly).collect();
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
        let mut groups = list_picker_actions(self, has_chats);
        if self.is_manager {
            name_groups_plainly(&mut groups);
        }
        Some(place_actions_box(
            &groups,
            self.actions.scroll(),
            size,
            colors,
            painter,
        ))
    }
}
