use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::account::claude_cli::ask_claude;
use crate::account::claude_version::{OLDEST_CLAUDE, update_claude};
use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::ask_box::ask_in_box;
use crate::features::intro::pick_spinner_frame;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use crate::skin::{Colors, Skin};
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaudeUpdateEnd {
    Updated(String),
    KeptOld,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Update,
    KeepOld,
    Leave,
}

fn list_update_actions(has_failed: bool) -> Vec<ActionGroup> {
    let mut choices = vec![ActionItem::on_bar(
        "enter",
        match has_failed {
            true => "try again",
            false => "update Claude",
        },
    )];
    if has_failed {
        choices.push(ActionItem::on_bar("g", "go on anyway"));
    }
    choices.push(ActionItem::on_bar("esc", "close launcher"));
    vec![
        ActionGroup::new("Update Claude", choices),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn is_leave_key(key: KeyEvent) -> bool {
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    key.code == KeyCode::Esc || has_ctrl && matches!(key.code, KeyCode::Char('c' | 'q'))
}

fn handle_first_key(key: KeyEvent) -> Option<Answer> {
    match key.code {
        KeyCode::Enter => Some(Answer::Update),
        _ => is_leave_key(key).then_some(Answer::Leave),
    }
}

fn handle_retry_key(key: KeyEvent) -> Option<Answer> {
    match key.code {
        KeyCode::Char('g') => Some(Answer::KeepOld),
        _ => handle_first_key(key),
    }
}

fn clean_words(words: &str) -> Vec<String> {
    let clean = |line: &str| -> String {
        line.chars()
            .filter(|glyph| !glyph.is_control() && !text::is_format_char(*glyph))
            .collect()
    };
    let lines: Vec<String> = words
        .lines()
        .map(clean)
        .filter(|line| !line.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(5)..].to_vec()
}

fn push_question(rows: &mut Rows, colors: &Colors, version: &str) {
    rows.push_wrapped(
        colors.text,
        "",
        &format!("You have Claude {version}. The launcher needs {OLDEST_CLAUDE} or newer."),
    );
    rows.push_blank();
    rows.push_wrapped(colors.dim, "", "Your chats stay as they are.");
}

fn push_failure(rows: &mut Rows, colors: &Colors, words: &str) {
    let lines = clean_words(words);
    if !lines.is_empty() {
        rows.push_wrapped(colors.text, "", "Claude says");
    }
    for line in &lines {
        rows.push_hanging(colors.dim, "  ", line);
    }
    rows.push_blank();
    rows.push_wrapped(
        colors.text,
        "",
        "Update Claude in a new terminal, then press Enter here.",
    );
}

fn place_question(
    size: (usize, usize),
    version: &str,
    failure: Option<&str>,
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "Claude update");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    let title = match failure {
        Some(words) => {
            push_failure(&mut rows, colors, words);
            "Claude could not update itself"
        }
        None => {
            push_question(&mut rows, colors, version);
            "Your Claude is outdated"
        }
    };
    let bar = describe_bar(&list_bar_items(&list_update_actions(failure.is_some())));
    place_box(
        painter,
        colors,
        size,
        title,
        &rows,
        Window::Offset(0),
        &Footer::with_keys(&bar),
    )
}

fn place_progress(
    size: (usize, usize),
    spinner: &str,
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "Claude update");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_wrapped(
        colors.text,
        "",
        &format!("{spinner} Updating Claude, this can take a few minutes."),
    );
    let bar = describe_bar(&[ActionItem::on_bar("esc", "close launcher")]);
    place_box(
        painter,
        colors,
        size,
        "Your Claude is outdated",
        &rows,
        Window::Offset(0),
        &Footer::with_keys(&bar),
    )
}

fn start_update() -> mpsc::Receiver<Result<String, String>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let search_path = std::env::var_os("PATH").unwrap_or_default();
        let ask = |args: &[&str]| {
            let output = ask_claude(&search_path, args)?;
            let words = [output.stdout, output.stderr].concat();
            Some(String::from_utf8_lossy(&words).into_owned())
        };
        let _ = sender.send(update_claude(&ask));
    });
    receiver
}

fn wait_for_update(
    session: &mut Session,
    skin: &Skin,
    painter: &Painter,
) -> Option<Result<String, String>> {
    let receiver = start_update();
    for frame in 0.. {
        let spinner = pick_spinner_frame(skin, painter.is_unicode(), frame);
        let placed = place_progress(session.size(), &spinner, &skin.colors, painter);
        draw_over_backdrop(session, &placed);
        let pressed = poll_input(Duration::from_millis(150));
        if matches!(pressed, Some(Input::Key(key)) if is_leave_key(key)) {
            return None;
        }
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => {}
            end => return Some(end.unwrap_or_else(|_| Err(String::new()))),
        }
    }
    None
}

pub fn ask_for_claude_update(
    session: &mut Session,
    skin: &Skin,
    painter: &Painter,
    version: &str,
) -> ClaudeUpdateEnd {
    let mut failure: Option<String> = None;
    loop {
        let handle_key = match failure {
            Some(_) => handle_retry_key,
            None => handle_first_key,
        };
        let answer = ask_in_box(
            session,
            &skin.colors,
            painter,
            &list_update_actions(failure.is_some()),
            &|size| place_question(size, version, failure.as_deref(), &skin.colors, painter),
            handle_key,
        );
        match answer {
            Answer::Update => {}
            Answer::KeepOld => return ClaudeUpdateEnd::KeptOld,
            Answer::Leave => return ClaudeUpdateEnd::Leave,
        }
        match wait_for_update(session, skin, painter) {
            Some(Ok(version)) => return ClaudeUpdateEnd::Updated(version),
            Some(Err(words)) => failure = Some(words),
            None => return ClaudeUpdateEnd::Leave,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    fn show(size: (usize, usize), failure: Option<&str>) -> Vec<String> {
        let painter = Painter::new(ColorMode::TrueColor, true);
        place_question(size, "2.1.300", failure, &builtin_skin().colors, &painter).rows
    }

    #[test]
    fn the_box_names_both_versions() {
        let text = show((140, 30), None).join("\n");
        assert!(text.contains("Your Claude is outdated"));
        assert!(text.contains("You have Claude 2.1.300. The launcher needs 2.1.335 or newer."));
        assert!(!text.contains("go on anyway"));
    }

    #[test]
    fn a_failure_shows_the_last_words_of_claude_without_control_characters() {
        let words = "1\n2\n3\n4\n5\n\nRun \u{1b}winget upgrade Anthropic.ClaudeCode\n";
        assert_eq!(
            clean_words(words),
            [
                "2",
                "3",
                "4",
                "5",
                "Run winget upgrade Anthropic.ClaudeCode"
            ]
        );
        let text = show((140, 30), Some(words)).join("\n");
        assert!(text.contains("Claude could not update itself"));
        assert!(text.contains("Run winget upgrade Anthropic.ClaudeCode"));
        assert!(text.contains("go on anyway"));
        assert!(!show((140, 30), Some("")).join("\n").contains("Claude says"));
    }

    #[test]
    fn every_box_fits_every_size() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = builtin_skin().colors;
        for width in 1..=100 {
            for height in 1..=20 {
                let size = (width, height);
                assert!(show(size, None).len() <= height);
                assert!(show(size, Some("a\nb\nc\nd\ne")).len() <= height);
                assert!(place_progress(size, "*", &colors, &painter).rows.len() <= height);
            }
        }
    }

    #[test]
    fn going_on_is_possible_only_after_a_failed_update() {
        let press = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let quit = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        assert_eq!(
            handle_first_key(press(KeyCode::Enter)),
            Some(Answer::Update)
        );
        assert_eq!(handle_first_key(press(KeyCode::Esc)), Some(Answer::Leave));
        assert_eq!(handle_first_key(quit), Some(Answer::Leave));
        assert_eq!(handle_first_key(press(KeyCode::Char('g'))), None);
        assert_eq!(
            handle_retry_key(press(KeyCode::Char('g'))),
            Some(Answer::KeepOld)
        );
        assert_eq!(
            handle_retry_key(press(KeyCode::Enter)),
            Some(Answer::Update)
        );
    }
}
