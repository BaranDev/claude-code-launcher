use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::chats::Chat;
use crate::chats::index::load_deleted_chats;
use crate::chats::retention::{
    KeepSource, LONG_KEEP_DAYS, count_expiring_chats, mark_expiring_chats, raise_keep_days,
    read_keep_limit,
};
use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::log::log_event;
use crate::settings::{Settings, describe_save_failure};
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::session::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepAnswer {
    Keep,
    NotNow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatCounts {
    pub expiring: usize,
    pub gone: usize,
}

fn describe_counts(counts: ChatCounts) -> Vec<String> {
    let expiring = match counts.expiring {
        0 => None,
        1 => Some("1 of your chats gets auto-deleted this week.".to_string()),
        count => Some(format!("{count} of your chats get auto-deleted this week.")),
    };
    let gone = match counts.gone {
        0 => None,
        1 => Some("1 older chat is already gone.".to_string()),
        count => Some(format!("{count} older chats are already gone.")),
    };
    [expiring, gone].into_iter().flatten().collect()
}

pub fn list_keep_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new(
            "Keep chats",
            vec![
                ActionItem::on_bar("enter", "keep my chats"),
                ActionItem::on_bar("esc", "leave it"),
                ActionItem::new("ctrl+c", "leave it"),
            ],
        ),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

pub fn place_keep_box(
    size: (usize, usize),
    counts: ChatCounts,
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "chat protection question");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(
        colors.text,
        "",
        "Claude deletes chats you have not used for 30 days, and it does not tell you.",
    );
    for line in describe_counts(counts) {
        rows.push_blank();
        rows.push_wrapped(colors.accent, "", &line);
    }
    rows.push_blank();
    rows.push_wrapped(colors.text, "", "Keep them for 10 years instead?");
    rows.push_blank();
    rows.push_wrapped(
        colors.dim,
        "",
        "This sets cleanupPeriodDays in Claude's settings.json. You can see the limit later in Ctrl+O.",
    );
    let bar = describe_bar(&list_bar_items(&list_keep_actions()));
    let footer = Footer {
        text: &bar,
        color: colors.dim,
    };
    place_box(
        painter,
        colors,
        size,
        " KEEP YOUR CHATS ",
        &rows,
        Window::Offset(0),
        &footer,
    )
}

pub fn handle_keep_key(key: KeyEvent) -> Option<KeepAnswer> {
    match (key.code, key.modifiers.contains(KeyModifiers::CONTROL)) {
        (KeyCode::Enter, _) => Some(KeepAnswer::Keep),
        (KeyCode::Esc, _) | (KeyCode::Char('c'), true) => Some(KeepAnswer::NotNow),
        _ => None,
    }
}

fn ask_to_keep(
    session: &mut Session,
    counts: ChatCounts,
    colors: &Colors,
    painter: &Painter,
) -> KeepAnswer {
    ask_in_box(
        session,
        colors,
        painter,
        &list_keep_actions(),
        &|size| place_keep_box(size, counts, colors, painter),
        handle_keep_key,
    )
}

pub fn is_question_ahead(settings: &Settings, launcher_dir: &Path) -> bool {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    !settings.keep_prompt_done && read_keep_limit(claude_dir).source == KeepSource::Default
}

pub fn should_ask(settings: &Settings, source: KeepSource) -> bool {
    settings.welcome_done && !settings.keep_prompt_done && source == KeepSource::Default
}

pub fn apply_answer(
    answer: KeepAnswer,
    settings: &mut Settings,
    chats: &mut [Chat],
    launcher_dir: &Path,
) -> Option<String> {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    if answer == KeepAnswer::Keep {
        if let Err(reason) = raise_keep_days(claude_dir, LONG_KEEP_DAYS) {
            return Some(format!("claude-launcher: could not keep chats, {reason}"));
        }
        mark_expiring_chats(
            chats,
            LONG_KEEP_DAYS,
            jiff::Timestamp::now().as_millisecond(),
        );
    }
    log_event(launcher_dir, &format!("keep_chats {answer:?}"));
    settings.keep_prompt_done = true;
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

pub fn show_keep_prompt_once(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
    chats: &mut [Chat],
) -> Option<String> {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    if !should_ask(settings, read_keep_limit(claude_dir).source) {
        return None;
    }
    let deleted = load_deleted_chats(claude_dir, &launcher_dir.join("cache"), launcher_dir);
    let counts = ChatCounts {
        expiring: count_expiring_chats(chats),
        gone: deleted.iter().filter(|chat| !chat.is_in_trash).count(),
    };
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let answer = ask_to_keep(session, counts, &skin.colors, &painter);
    apply_answer(answer, settings, chats, launcher_dir)
}

#[cfg(test)]
mod tests;
