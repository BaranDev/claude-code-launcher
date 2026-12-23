use std::fs;
use std::path::{MAIN_SEPARATOR, Path};

use crossterm::event::KeyCode;
use tempfile::TempDir;

use super::tests::{chat, ctrl, key, open_picker, truecolor, type_text, visible_text};
use super::*;
use crate::scene::ImageSet;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::text;

fn missing_path(root: &TempDir, tail: &str) -> String {
    format!("{}{MAIN_SEPARATOR}{tail}", root.path().display())
}

fn type_and_enter(picker: &mut Picker, typed: &str, layout: &Layout, home: &Path) -> Action {
    type_text(picker, typed, &[], layout);
    picker.handle(key(KeyCode::Enter), &[], layout, home)
}

#[test]
fn missing_path_offers_create() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let typed = missing_path(&root, "new");
    let action = type_and_enter(&mut picker, &typed, &layout, root.path());
    assert_eq!(action, Action::Redraw);
    assert!(picker.is_confirming_create());
    assert!(!root.path().join("new").exists());
    let message = picker.message.clone().unwrap();
    assert!(message.starts_with("create "), "{message}");
    assert!(message.ends_with(" and start a chat there?"), "{message}");
    let layout = layout.with_message_row();
    let skin = builtin_skin();
    let rows = render_picker(&picker, &[], &skin, &[], &layout, &truecolor());
    let screen: String = rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(screen.contains("and start a chat there?"), "{screen}");
    assert!(screen.contains("enter create"), "{screen}");
    assert!(screen.contains("esc cancel"), "{screen}");
}

#[test]
fn plain_words_never_offer_create() {
    let layout = layout_for(120, 40, false);
    for typed in ["zzzz", "new folder", "foo bar baz"] {
        let mut picker = open_picker(&[]);
        let action = type_and_enter(&mut picker, typed, &layout, Path::new("/"));
        assert_eq!(action, Action::Redraw, "{typed}");
        assert!(!picker.is_confirming_create(), "{typed}");
        assert_eq!(
            picker.message.as_deref(),
            Some(format!("no chat or folder matches \"{typed}\"").as_str())
        );
    }
}

#[test]
fn enter_on_confirm_creates_and_starts_chat() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let typed = missing_path(&root, "a/b/c");
    type_and_enter(&mut picker, &typed, &layout, root.path());
    let action = picker.handle(key(KeyCode::Enter), &[], &layout, root.path());
    let created = root.path().join("a").join("b").join("c");
    assert!(created.is_dir());
    let Action::Done(Outcome::NewChat { dir }) = action else {
        panic!("expected NewChat, got {action:?}");
    };
    assert_eq!(
        fs::canonicalize(dir).unwrap(),
        fs::canonicalize(created).unwrap()
    );
    assert!(!picker.is_confirming_create());
}

#[test]
fn esc_cancels_and_creates_nothing() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    for cancel in [KeyCode::Esc, KeyCode::Char('x'), KeyCode::Backspace] {
        let mut picker = open_picker(&[]);
        let typed = missing_path(&root, "never");
        type_and_enter(&mut picker, &typed, &layout, root.path());
        let query = picker.query.clone();
        let action = picker.handle(key(cancel), &[], &layout, root.path());
        assert_eq!(action, Action::Redraw);
        assert!(!picker.is_confirming_create());
        assert_eq!(picker.message, None);
        assert_eq!(picker.query, query);
        assert!(!root.path().join("never").exists());
    }
}

#[test]
fn ctrl_q_quits_without_creating() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let typed = missing_path(&root, "never");
    type_and_enter(&mut picker, &typed, &layout, root.path());
    let action = picker.handle(ctrl('q'), &[], &layout, root.path());
    assert_eq!(action, Action::Done(Outcome::Quit));
    assert!(!root.path().join("never").exists());
}

#[test]
fn ctrl_c_leaves_without_creating() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let typed = missing_path(&root, "never");
    type_and_enter(&mut picker, &typed, &layout, root.path());
    let action = picker.handle(ctrl('c'), &[], &layout, root.path());
    assert_eq!(action, Action::Done(Outcome::Leave));
    assert!(!root.path().join("never").exists());
}

#[test]
fn click_cancels_the_offer() {
    let root = TempDir::new().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let typed = missing_path(&root, "never");
    type_and_enter(&mut picker, &typed, &layout, root.path());
    picker.handle(Input::Click { col: 3, row: 3 }, &[], &layout, root.path());
    assert!(!picker.is_confirming_create());
    assert!(!root.path().join("never").exists());
}

#[test]
fn file_in_the_way_shows_error() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("taken"), "x").unwrap();
    let layout = layout_for(120, 40, false);
    for tail in ["taken", "taken/child"] {
        let mut picker = open_picker(&[]);
        let typed = missing_path(&root, tail);
        type_and_enter(&mut picker, &typed, &layout, root.path());
        let action = picker.handle(key(KeyCode::Enter), &[], &layout, root.path());
        assert_eq!(action, Action::Redraw, "{tail}");
        assert!(!picker.is_confirming_create());
        assert_eq!(picker.message_kind, PopupKind::Problem);
        let message = picker.message.clone().unwrap();
        assert!(
            message.starts_with("could not create the folder"),
            "{message}"
        );
        assert!(root.path().join("taken").is_file());
    }
}

#[test]
fn create_folder_refuses_a_file() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("taken");
    fs::write(&file, "x").unwrap();
    assert!(create_folder(&file).is_err());
    assert!(file.is_file());
    let nested = root.path().join("x").join("y");
    create_folder(&nested).unwrap();
    assert!(nested.is_dir());
    create_folder(&nested).unwrap();
}

#[test]
fn quoted_tilde_and_unicode_missing_paths_resolve() {
    let root = TempDir::new().unwrap();
    let home = root.path();
    let base = home.to_string_lossy().into_owned();
    let missing = |name: &str| FolderTarget::Missing(home.join(name));
    assert_eq!(
        find_folder_target(&format!("\"{base}/proj x\""), home),
        Some(missing("proj x"))
    );
    assert_eq!(
        find_folder_target(&format!("'{base}/proj x'"), home),
        Some(missing("proj x"))
    );
    assert_eq!(
        find_folder_target("~/ğüş/yeni", home),
        Some(missing("ğüş/yeni"))
    );
    assert_eq!(find_folder_target("~\\ğüş", home), Some(missing("ğüş")));
    fs::create_dir_all(home.join("there")).unwrap();
    assert_eq!(
        find_folder_target("~/there", home),
        Some(FolderTarget::Existing(home.join("there")))
    );
    assert_eq!(find_folder_target("zzzz", home), None);
    assert_eq!(find_folder_target("two words", home), None);
    assert_eq!(find_folder_target("", home), None);
}

#[test]
fn folders_view_offers_create_for_a_typed_missing_path() {
    let root = TempDir::new().unwrap();
    let chats = vec![chat("Alpha", &root.path().to_string_lossy(), &["hi"])];
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(ctrl('n'), &chats, &layout, root.path());
    let typed = missing_path(&root, "fresh/dir");
    type_text(&mut picker, &typed, &chats, &layout);
    assert!(picker.hits.is_empty());
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert!(picker.is_confirming_create());
    picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert!(root.path().join("fresh").join("dir").is_dir());
}

#[test]
fn renders_every_size_with_the_confirm_line() {
    let root = TempDir::new().unwrap();
    let skin = builtin_skin();
    let chats = vec![chat("日本語のチャット 🎉 e\u{301}", "/home/u", &["hi"])];
    let typed = missing_path(&root, "日本語 folder/ğüş");
    let images = ImageSet::default();
    let today = jiff::civil::date(2026, 12, 19);
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            let header = header_lines(&chats, &skin, &images, &painter, w, "Baran", 14, today);
            for h in 1..=60 {
                let layout = layout_for(w, h, true);
                let mut picker = open_picker(&chats);
                type_text(&mut picker, &typed, &chats, &layout);
                picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
                assert!(picker.is_confirming_create());
                let layout = layout.with_message_row();
                let rows = render_picker(&picker, &chats, &skin, &header, &layout, &painter);
                assert_eq!(rows.len(), h, "rows at {w}x{h}");
                for row in &rows {
                    assert_eq!(text::width(&visible_text(row)), w, "width at {w}x{h}");
                }
            }
        }
    }
    assert!(!root.path().join("日本語 folder").exists());
}
