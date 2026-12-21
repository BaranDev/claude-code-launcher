use super::Picker;

pub(super) struct Hint {
    pub key: &'static str,
    pub action: String,
}

fn make_hint(key: &'static str, action: &str) -> Hint {
    Hint {
        key,
        action: action.to_string(),
    }
}

fn list_hints(has_chats: bool, has_animations: bool) -> Vec<Hint> {
    let animations = match has_animations {
        true => "animations on",
        false => "animations off",
    };
    if !has_chats {
        return vec![
            make_hint("ctrl+n", "new chat"),
            make_hint("ctrl-a", animations),
            make_hint("F1", "status"),
            make_hint("ctrl+o", "settings"),
            make_hint("esc", "shell"),
        ];
    }
    vec![
        make_hint("↑↓ wheel", "move"),
        make_hint("enter / double-click", "resume"),
        make_hint("type", "filter"),
        make_hint("ctrl+r", "rename"),
        make_hint("ctrl+f", "favorite"),
        make_hint("ctrl+s", "mark"),
        make_hint("ctrl+g", "group"),
        make_hint("ctrl+n", "new chat"),
        make_hint("ctrl-a", animations),
        make_hint("F1", "status"),
        make_hint("ctrl+o", "settings"),
        make_hint("esc", "shell"),
        make_hint("ctrl+q", "close"),
    ]
}

fn folder_hints(has_chats: bool) -> Vec<Hint> {
    let leave = match has_chats {
        true => "back",
        false => "shell",
    };
    vec![
        make_hint("↑↓ wheel", "move"),
        make_hint("enter", "new chat here"),
        make_hint("tab", "open folder"),
        make_hint("esc", leave),
        make_hint("type", "filter"),
        make_hint("ctrl+q", "close"),
    ]
}

pub(super) fn pick_hints(picker: &Picker, has_chats: bool) -> Vec<Hint> {
    match (
        picker.is_confirming_create(),
        picker.is_renaming(),
        picker.is_folder_view,
    ) {
        (true, _, _) => vec![make_hint("enter", "create"), make_hint("esc", "cancel")],
        (false, true, _) => vec![make_hint("enter", "save"), make_hint("esc", "cancel")],
        (false, false, true) => folder_hints(has_chats),
        (false, false, false) => list_hints(has_chats, picker.has_animations),
    }
}
