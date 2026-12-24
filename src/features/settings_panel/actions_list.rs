use crate::features::actions::{ActionGroup, ActionItem};

pub fn list_settings_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Move",
            vec![
                ActionItem::on_bar("Up/Down", "move"),
                ActionItem::new("wheel", "move"),
            ],
        ),
        ActionGroup::new(
            "Change",
            vec![
                ActionItem::on_bar("Enter", "change"),
                ActionItem::new("Space", "change"),
                ActionItem::new("Left/Right", "change"),
            ],
        ),
        ActionGroup::new(
            "Screen",
            vec![
                ActionItem::on_bar("Esc", "close"),
                ActionItem::new("ctrl+o", "close"),
                ActionItem::new("ctrl+a", "animations"),
                ActionItem::on_bar("ctrl+k", "actions"),
            ],
        ),
    ]
}
