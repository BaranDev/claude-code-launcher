use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use super::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::chats::Chat;
use crate::chats::index::IndexProgress;
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::input::poll_input;
use crate::term::session::Session;

pub fn list_tips() -> &'static [&'static str] {
    &[
        "Ctrl+F stars a chat or a group so it stays on top",
        "Ctrl+G picks chats for a group, then groups them",
        "Ctrl+D switches between All Chats and Folder View",
        "Type @name to search chat names only",
        "Ctrl+R renames the highlighted chat or group",
        "Ctrl+O picks a skin and how many chats a page shows",
    ]
}

pub fn pick_tip(elapsed: Duration) -> &'static str {
    let tips = list_tips();
    let index = (elapsed.as_secs() / 4) as usize % tips.len();
    tips[index]
}

fn group_thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        let is_group_start = index > 0 && (digits.len() - index).is_multiple_of(3);
        if is_group_start {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn describe_progress(done: usize, total: usize) -> String {
    match total {
        0 => "loading chats".to_string(),
        _ => format!(
            "indexing {} / {} chats",
            group_thousands(done),
            group_thousands(total)
        ),
    }
}

pub fn poll_chats(receiver: &Receiver<Vec<Chat>>) -> Option<Vec<Chat>> {
    match receiver.try_recv() {
        Ok(chats) => Some(chats),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Vec::new()),
    }
}

pub fn place_loading_box(
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
    progress_line: &str,
    tip: &str,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "loading screen");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_text(colors.text, progress_line);
    rows.push_blank();
    rows.push_wrapped(colors.dim, "", tip);
    let footer = Footer {
        text: "",
        color: colors.dim,
    };
    place_box(
        painter,
        colors,
        size,
        " Claude Launcher ",
        &rows,
        Window::Follow,
        &footer,
    )
}

fn draw_loading_box(
    session: &mut Session,
    skin: &Skin,
    progress: &IndexProgress,
    elapsed: Duration,
) {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let done = progress.done.load(Ordering::Relaxed);
    let total = progress.total.load(Ordering::Relaxed);
    let progress_line = describe_progress(done, total);
    let placed = place_loading_box(
        session.size(),
        &skin.colors,
        &painter,
        &progress_line,
        pick_tip(elapsed),
    );
    session.draw_block(&placed.rows, placed.left, placed.top);
}

pub fn wait_for_chats(
    session: &mut Session,
    skin: &Skin,
    receiver: &Receiver<Vec<Chat>>,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let started = Instant::now();
    session.clear();
    loop {
        if let Some(chats) = poll_chats(receiver) {
            return chats;
        }
        let elapsed = started.elapsed();
        if elapsed >= Duration::from_millis(150) {
            draw_loading_box(session, skin, progress, elapsed);
        }
        let _ = poll_input(Duration::from_millis(50));
    }
}
