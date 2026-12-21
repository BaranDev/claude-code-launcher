use super::sections::SCENE_SECTION;
use super::state::EditorState;
use crate::features::actions::{ActionGroup, ActionItem};

fn bar(key: &str, label: &str) -> ActionItem {
    ActionItem::on_bar(key, label)
}

fn item(key: &str, label: &str) -> ActionItem {
    ActionItem::new(key, label)
}

fn screen_group() -> ActionGroup {
    ActionGroup::new("Screen", vec![bar("ctrl+k", "actions")])
}

fn is_layer_list(state: &EditorState) -> bool {
    state.section == SCENE_SECTION && state.open_layer.is_none()
}

fn leave_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Leave",
            vec![
                bar("s", "save"),
                bar("d", "discard"),
                bar("Esc", "keep editing"),
            ],
        ),
        screen_group(),
    ]
}

fn import_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Import",
            vec![
                bar("Type", "the PNG path"),
                item("Tab", "complete"),
                bar("Enter", "import"),
                bar("Esc", "cancel"),
            ],
        ),
        screen_group(),
    ]
}

fn value_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Value",
            vec![
                bar("Type", "the value"),
                bar("Enter", "set"),
                bar("Esc", "cancel"),
            ],
        ),
        screen_group(),
    ]
}

fn layer_type_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Layer",
            vec![
                item("Left/Right", "type"),
                bar("Enter", "add"),
                bar("Esc", "cancel"),
            ],
        ),
        screen_group(),
    ]
}

fn layer_list_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Layers",
            vec![
                bar("Ctrl+S", "save"),
                bar("Esc", "close"),
                bar("Enter", "open"),
                item("n", "add"),
                item("c", "copy"),
                item("Del", "remove"),
                item("Alt+Up/Down", "order"),
                item("Tab", "pane"),
                item("p", "preview"),
            ],
        ),
        screen_group(),
    ]
}

fn field_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Edit",
            vec![
                bar("Ctrl+S", "save"),
                bar("Esc", "close"),
                bar("Enter", "edit"),
                item("Space", "toggle"),
                item("Left/Right", "step"),
                item("Tab", "pane"),
                item("p", "preview"),
            ],
        ),
        screen_group(),
    ]
}

pub fn list_editor_actions(state: &EditorState) -> Vec<ActionGroup> {
    if state.leave_prompt.is_some() {
        return leave_actions();
    }
    if state.import_path.is_some() {
        return import_actions();
    }
    if state.input.is_some() {
        return value_actions();
    }
    if state.new_layer_type.is_some() {
        return layer_type_actions();
    }
    match is_layer_list(state) {
        true => layer_list_actions(),
        false => field_actions(),
    }
}
