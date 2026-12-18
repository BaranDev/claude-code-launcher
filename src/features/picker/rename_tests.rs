use std::fs;
use std::path::Path;

use crossterm::event::KeyCode;
use tempfile::TempDir;

use super::tests::{chat, ctrl, key, open_picker, screen_text, truecolor, type_text, visible_text};
use super::*;
use crate::scene::ImageSet;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::text;

const ORIGINAL: &str = "{\"type\":\"user\"}\n";

fn chats_with_transcripts(root: &TempDir, titles: &[&str]) -> Vec<Chat> {
    titles
        .iter()
        .map(|title| {
            let mut chat = chat(title, "/tmp/x", &["first prompt"]);
            let path = root.path().join(format!("{}.jsonl", chat.id));
            fs::write(&path, ORIGINAL).unwrap();
            chat.transcript = path;
            chat
        })
        .collect()
}

fn type_into_rename(picker: &mut Picker, chats: &[Chat], layout: &Layout, typed: &str) {
    for letter in typed.chars() {
        picker.handle(key(KeyCode::Char(letter)), chats, layout, Path::new("/"));
    }
}

fn press(picker: &mut Picker, code: KeyCode, chats: &[Chat], layout: &Layout) -> Action {
    picker.handle(key(code), chats, layout, Path::new("/"))
}

fn transcript_text(chat: &Chat) -> String {
    fs::read_to_string(&chat.transcript).unwrap()
}

#[test]
fn ctrl_r_opens_rename_prefilled() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha Chat", "Beta Chat"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    let action = picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    assert_eq!(action, Action::Redraw);
    assert!(picker.is_renaming());
    assert_eq!(picker.edited_text(), ("Alpha Chat", 10));
    let screen = screen_text(&picker, &chats, 120, 40);
    assert!(screen.contains(" RENAME "), "{screen}");
    assert!(screen.contains("› Alpha Chat"), "{screen}");
    assert!(screen.contains("enter save"), "{screen}");
}

#[test]
fn enter_saves_and_updates_the_row() {
    let root = TempDir::new().unwrap();
    let mut chats = chats_with_transcripts(&root, &["Alpha Chat", "Beta Chat"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    press(&mut picker, KeyCode::Down, &chats, &layout);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    type_into_rename(&mut picker, &chats, &layout, " Renamed");
    let action = press(&mut picker, KeyCode::Enter, &chats, &layout);
    picker.apply_saved_title(&mut chats);
    assert_eq!(action, Action::Redraw);
    assert!(!picker.is_renaming());
    assert_eq!(chats[1].title, "Beta Chat Renamed");
    assert_eq!(chats[0].title, "Alpha Chat");
    assert_eq!(picker.selected, 1);
    assert_eq!(picker.message.as_deref(), Some("renamed"));
    assert!(picker.is_notice);
    let written = transcript_text(&chats[1]);
    assert!(written.contains("\"customTitle\":\"Beta Chat Renamed\""));
    assert!(written.contains("\"agentName\":\"Beta Chat Renamed\""));
    assert_eq!(transcript_text(&chats[0]), ORIGINAL);
    let screen = screen_text(&picker, &chats, 120, 40);
    assert!(screen.contains("Beta Chat Renamed"), "{screen}");
}

#[test]
fn esc_cancels_and_restores_the_query() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha Chat", "Beta Chat"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "beta", &chats, &layout);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    type_into_rename(&mut picker, &chats, &layout, " more");
    press(&mut picker, KeyCode::Esc, &chats, &layout);
    assert!(!picker.is_renaming());
    assert_eq!(picker.query, "@name beta");
    assert_eq!(picker.cursor, 10);
    assert_eq!(picker.hits.len(), 1);
    assert_eq!(transcript_text(&chats[1]), ORIGINAL);
    assert_eq!(picker.saved_title, None);
}

#[test]
fn empty_or_unchanged_title_cancels() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    press(&mut picker, KeyCode::Enter, &chats, &layout);
    assert!(!picker.is_renaming());
    assert_eq!(picker.message, None);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    for _ in 0..5 {
        press(&mut picker, KeyCode::Backspace, &chats, &layout);
    }
    assert_eq!(picker.edited_text().0, "");
    press(&mut picker, KeyCode::Enter, &chats, &layout);
    assert!(!picker.is_renaming());
    assert_eq!(picker.message, None);
    assert_eq!(picker.saved_title, None);
    assert_eq!(transcript_text(&chats[0]), ORIGINAL);
}

#[test]
fn ctrl_r_does_nothing_in_folders_view() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('n'), &chats, &layout, Path::new("/"));
    let action = picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    assert_eq!(action, Action::None);
    assert!(!picker.is_renaming());
}

#[test]
fn ctrl_r_does_nothing_without_a_highlighted_chat() {
    let chats = Vec::new();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&chats);
    let action = picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    assert_eq!(action, Action::None);
    assert!(!picker.is_renaming());
}

#[test]
fn ctrl_r_does_nothing_while_the_popup_is_open() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "@", &chats, &layout);
    assert!(picker.is_popup_visible(&layout));
    let action = picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    assert_eq!(action, Action::None);
    assert!(!picker.is_renaming());
}

#[test]
fn write_failure_shows_a_message() {
    let root = TempDir::new().unwrap();
    let mut chats = chats_with_transcripts(&root, &["Alpha"]);
    chats[0].transcript = root.path().join("gone.jsonl");
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    type_into_rename(&mut picker, &chats, &layout, "x");
    press(&mut picker, KeyCode::Enter, &chats, &layout);
    picker.apply_saved_title(&mut chats);
    assert!(!picker.is_renaming());
    assert_eq!(chats[0].title, "Alpha");
    assert!(!picker.is_notice);
    assert_eq!(
        picker.message.as_deref(),
        Some("chat file is missing, not renamed")
    );
    assert!(!root.path().join("gone.jsonl").exists());
}

#[test]
fn clicks_and_navigation_keys_behave_while_renaming() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["Alpha", "Beta"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    press(&mut picker, KeyCode::Down, &chats, &layout);
    picker.handle(Input::Wheel(1), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 0);
    assert!(picker.is_renaming());
    let area = layout.list_area();
    let click = Input::Click {
        col: area.x as u16 + 2,
        row: area.y as u16,
    };
    picker.handle(click, &chats, &layout, Path::new("/"));
    assert!(!picker.is_renaming());
}

#[test]
fn rename_field_edits_at_the_cursor() {
    let root = TempDir::new().unwrap();
    let chats = chats_with_transcripts(&root, &["日本語"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('r'), &chats, &layout, Path::new("/"));
    press(&mut picker, KeyCode::Home, &chats, &layout);
    type_into_rename(&mut picker, &chats, &layout, "ğ");
    press(&mut picker, KeyCode::Right, &chats, &layout);
    press(&mut picker, KeyCode::Delete, &chats, &layout);
    assert_eq!(picker.edited_text(), ("ğ日語", 2));
    press(&mut picker, KeyCode::End, &chats, &layout);
    press(&mut picker, KeyCode::Backspace, &chats, &layout);
    assert_eq!(picker.edited_text(), ("ğ日", 2));
}

#[test]
fn renders_every_size_with_the_rename_field_open() {
    let skin = builtin_skin();
    let chats = vec![chat(
        "日本語のチャット 🎉 e\u{301} long title",
        "/home/u",
        &["hi"],
    )];
    let images = ImageSet::default();
    let today = jiff::civil::date(2026, 12, 18);
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            let header = header_lines(&chats, &skin, &images, &painter, w, "Baran", 14, today);
            for h in 1..=60 {
                let mut picker = open_picker(&chats);
                picker.handle(ctrl('r'), &chats, &layout_for(w, h, true), Path::new("/"));
                picker.message = (h % 2 == 0).then(|| "chat file is missing".to_string());
                let layout = layout_for(w, h, true);
                let layout = match picker.message {
                    Some(_) => layout.with_message_row(),
                    None => layout,
                };
                let rows = render_picker(&picker, &chats, &skin, &header, &layout, &painter);
                assert_eq!(rows.len(), h, "rows at {w}x{h}");
                for row in &rows {
                    assert_eq!(text::width(&visible_text(row)), w, "width at {w}x{h}");
                }
            }
        }
    }
}

#[test]
fn rename_hint_drops_before_settings() {
    for width in 1..200 {
        let hints = super::hints::pick_hints(false, true, true, width);
        let has_key = |key: &str| hints.iter().any(|hint| hint.key == key);
        assert!(!has_key("ctrl+o") || has_key("esc"), "{width}");
        assert!(!has_key("ctrl+r") || has_key("ctrl+o"), "{width}");
    }
    let wide = super::hints::pick_hints(false, true, true, 200);
    assert!(wide.iter().any(|hint| hint.key == "ctrl+r"));
}
