use crate::text;

pub(super) struct Hint {
    pub key: &'static str,
    pub action: String,
    pub keep_rank: u8,
}

fn make_hint(key: &'static str, action: &str, keep_rank: u8) -> Hint {
    Hint {
        key,
        action: action.to_string(),
        keep_rank,
    }
}

fn list_hints(has_chats: bool, has_animations: bool) -> Vec<Hint> {
    let animations = match has_animations {
        true => "animations on",
        false => "animations off",
    };
    if !has_chats {
        return vec![
            make_hint("ctrl+n", "new chat", 3),
            make_hint("ctrl-a", animations, 1),
            make_hint("F1", "status", 2),
            make_hint("ctrl+o", "settings", 4),
            make_hint("esc", "shell", 5),
        ];
    }
    vec![
        make_hint("↑↓ wheel", "move", 2),
        make_hint("enter / double-click", "resume", 9),
        make_hint("type", "filter", 1),
        make_hint("ctrl+r", "rename", 4),
        make_hint("ctrl+n", "new chat", 5),
        make_hint("ctrl-a", animations, 3),
        make_hint("F1", "status", 6),
        make_hint("ctrl+o", "settings", 7),
        make_hint("esc", "shell", 8),
        make_hint("ctrl+q", "close", 0),
    ]
}

fn folder_hints(has_chats: bool) -> Vec<Hint> {
    let leave = match has_chats {
        true => "back",
        false => "shell",
    };
    vec![
        make_hint("↑↓ wheel", "move", 1),
        make_hint("enter", "new chat here", 5),
        make_hint("tab", "open folder", 4),
        make_hint("esc", leave, 3),
        make_hint("type", "filter", 2),
        make_hint("ctrl+q", "close", 0),
    ]
}

pub(super) fn pick_hints(
    is_folder_view: bool,
    has_chats: bool,
    has_animations: bool,
    width: usize,
) -> Vec<Hint> {
    let mut hints = match is_folder_view {
        true => folder_hints(has_chats),
        false => list_hints(has_chats, has_animations),
    };
    fit_hints(&mut hints, width);
    hints
}

pub(super) fn pick_rename_hints(width: usize) -> Vec<Hint> {
    let mut hints = vec![make_hint("enter", "save", 1), make_hint("esc", "cancel", 2)];
    fit_hints(&mut hints, width);
    hints
}

pub(super) fn pick_create_hints(width: usize) -> Vec<Hint> {
    let mut hints = vec![
        make_hint("enter", "create", 1),
        make_hint("esc", "cancel", 2),
    ];
    fit_hints(&mut hints, width);
    hints
}

fn fit_hints(hints: &mut Vec<Hint>, width: usize) {
    while !hints.is_empty() && measure_hints(hints) + 1 > width {
        let lowest = hints
            .iter()
            .enumerate()
            .min_by_key(|(_, hint)| hint.keep_rank)
            .map_or(0, |(index, _)| index);
        hints.remove(lowest);
    }
}

fn measure_hints(hints: &[Hint]) -> usize {
    let words: usize = hints
        .iter()
        .map(|hint| text::width(hint.key) + 1 + text::width(&hint.action))
        .sum();
    words + 3 * hints.len().saturating_sub(1)
}
