use std::path::{MAIN_SEPARATOR, Path};

use crossterm::event::KeyCode;

use super::tests::{
    chat, chats_in, ctrl, key, open_picker, screen_text, truecolor, type_text, visible_text,
};
use super::*;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::text;

fn type_at(picker: &mut Picker, typed: &str, chats: &[Chat], layout: &Layout, home: &Path) {
    for letter in typed.chars() {
        picker.handle(key(KeyCode::Char(letter)), chats, layout, home);
    }
}

fn open_folders(chats: &[Chat], root: &Path) -> (Picker, Layout) {
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(chats);
    picker.handle(ctrl('n'), chats, &layout, root);
    (picker, layout)
}

#[test]
fn ctrl_n_opens_folders_with_highlighted_folder_selected() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    assert_eq!(
        picker.handle(ctrl('n'), &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(picker.query, "@folder ");
    assert_eq!(picker.cursor, 8);
    assert_eq!(picker.folders.rows.len(), 3);
    assert_eq!(picker.selected, 1);
    assert_eq!(picker.folders.rows[1].dir, chats[1].dir);
}

#[test]
fn ctrl_n_without_a_matching_folder_selects_the_first_row() {
    let root = tempfile::tempdir().unwrap();
    let mut chats = chats_in(root.path(), &["alpha", "beta"]);
    chats.push(chat("gone", "/definitely/not/here", &[]));
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.selected = 2;
    picker.handle(ctrl('n'), &chats, &layout, root.path());
    assert_eq!(picker.selected, 0);
    assert_eq!(picker.folders.rows.len(), 2);
}

#[test]
fn ctrl_n_again_returns_to_chats() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    picker.handle(ctrl('n'), &chats, &layout, root.path());
    assert_eq!(picker.query, "@name ");
    assert_eq!(picker.hits.len(), 2);
    assert!(!picker.is_folder_view);
}

#[test]
fn esc_in_folders_returns_to_chats_and_does_not_leave() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    let action = picker.handle(key(KeyCode::Esc), &chats, &layout, root.path());
    assert_eq!(action, Action::Redraw);
    assert_eq!(picker.query, "@name ");
    assert_eq!(
        picker.handle(key(KeyCode::Esc), &chats, &layout, root.path()),
        Action::Done(Outcome::Leave)
    );
}

#[test]
fn enter_on_folder_row_starts_new_chat() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    assert_eq!(
        picker.handle(key(KeyCode::Enter), &chats, &layout, root.path()),
        Action::Done(Outcome::NewChat {
            dir: chats[1].dir.clone()
        })
    );
}

#[test]
fn double_click_on_folder_row_starts_new_chat() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    let area = layout.list_area();
    let click = Input::Click {
        col: (area.x + 5) as u16,
        row: (area.y + 2) as u16,
    };
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Done(Outcome::NewChat {
            dir: chats[2].dir.clone()
        })
    );
}

#[test]
fn tab_drills_into_the_highlighted_folder() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    std::fs::create_dir_all(root.path().join("alpha/inner")).unwrap();
    let (mut picker, layout) = open_folders(&chats, root.path());
    picker.handle(key(KeyCode::Tab), &chats, &layout, root.path());
    assert_eq!(
        picker.query,
        format!("@folder {}{MAIN_SEPARATOR}", chats[0].dir)
    );
    assert_eq!(picker.cursor, picker.query.chars().count());
    assert_eq!(picker.folders.rows[0].dir, chats[0].dir);
    assert_eq!(picker.folders.rows.len(), 2);
    assert!(picker.folders.rows[1].dir.ends_with("inner"));
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    picker.handle(key(KeyCode::Tab), &chats, &layout, root.path());
    assert!(picker.query.ends_with(&format!("inner{MAIN_SEPARATOR}")));
}

#[test]
fn tab_in_the_chat_list_still_does_nothing() {
    let chats = vec![chat("one", "/tmp/x", &[])];
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(
        picker.handle(key(KeyCode::Tab), &chats, &layout, Path::new("/")),
        Action::None
    );
    assert_eq!(picker.query, "@name ");
}

#[test]
fn typing_filters_folders() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    type_text(&mut picker, "bet", &chats, &layout);
    assert_eq!(picker.folders.rows.len(), 1);
    assert_eq!(picker.folders.rows[0].dir, chats[1].dir);
    assert_eq!(picker.hits.len(), 1);
}

#[test]
fn typing_a_path_lists_disk_folders_and_enter_picks_one() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha"]);
    std::fs::create_dir_all(root.path().join("zeta dir")).unwrap();
    let (mut picker, layout) = open_folders(&chats, root.path());
    type_at(&mut picker, "~/zeta", &chats, &layout, root.path());
    assert_eq!(picker.folders.rows.len(), 1);
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    let Action::Done(Outcome::NewChat { dir }) = action else {
        panic!("expected a new chat, got {action:?}");
    };
    assert!(dir.ends_with("zeta dir"));
}

#[test]
fn enter_with_no_rows_keeps_the_path_fallback_and_message() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    type_text(&mut picker, "zzzz", &chats, &layout);
    assert!(picker.folders.rows.is_empty());
    assert_eq!(
        picker.handle(key(KeyCode::Enter), &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(
        picker.message.as_deref(),
        Some("no chat or folder matches \"zzzz\"")
    );
}

#[test]
fn no_chats_opens_in_folders() {
    let mut picker = Picker::new();
    picker.open(&[]);
    assert_eq!(picker.query, "@folder ");
    assert!(picker.is_folder_view);
    let chats = [chat("x", "/tmp/x", &[])];
    let mut with_chats = Picker::new();
    with_chats.open(&chats);
    assert_eq!(with_chats.query, "@name ");
}

#[test]
fn autocomplete_offers_folder() {
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&[]);
    picker.query = String::new();
    picker.cursor = 0;
    type_text(&mut picker, "@fo", &[], &layout);
    let items = picker.suggestions.as_ref().map(|found| found.items.len());
    assert_eq!(items, Some(1));
    picker.handle(key(KeyCode::Tab), &[], &layout, Path::new("/"));
    assert_eq!(picker.query, "@folder ");
    assert!(picker.is_folder_view);
}

#[test]
fn folder_view_renders_labels_scope_and_hints() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (picker, _) = open_folders(&chats, root.path());
    let screen = screen_text(&picker, &chats, 150, 40);
    assert!(screen.contains("NEW CHAT"));
    assert!(screen.contains("FOLDERS"));
    assert!(screen.contains("folder search enabled"));
    assert!(!screen.contains("name search enabled"));
    assert!(screen.contains("enter new chat here"));
    assert!(screen.contains("tab open folder"));
    assert!(screen.contains("esc back"));
    assert!(screen.contains("alpha"));
    assert!(screen.contains("1 chat"));
}

#[test]
fn chat_list_footer_offers_ctrl_n() {
    let chats = vec![chat("one", "/tmp/x", &[])];
    let screen = screen_text(&open_picker(&chats), &chats, 200, 40);
    assert!(screen.contains("ctrl+n new chat"));
    assert!(!screen.contains("folder + enter"));
}

#[test]
fn folder_details_show_count_and_recent_titles() {
    let root = tempfile::tempdir().unwrap();
    let mut chats = chats_in(root.path(), &["alpha", "beta"]);
    let mut second = chats[0].clone();
    second.title = "Newer alpha chat".to_string();
    second.ts_ms += 5_000;
    chats.push(second);
    let (picker, _) = open_folders(&chats, root.path());
    assert_eq!(picker.folders.rows[0].dir, chats[0].dir);
    let screen = screen_text(&picker, &chats, 150, 40);
    assert!(screen.contains("2 chats here"), "{screen}");
    assert!(screen.contains("› Newer alpha chat"));
    assert!(screen.contains("› alpha"));
    assert!(screen.contains("last use"));
}

#[test]
fn folder_details_without_chats_say_so() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha"]);
    std::fs::create_dir_all(root.path().join("fresh")).unwrap();
    let (mut picker, layout) = open_folders(&chats, root.path());
    type_at(&mut picker, "~/fresh", &chats, &layout, root.path());
    let screen = screen_text(&picker, &chats, 150, 40);
    assert!(screen.contains("no chats here yet"));
}

#[test]
fn folder_view_renders_every_size_without_panic() {
    let root = tempfile::tempdir().unwrap();
    let mut chats = chats_in(root.path(), &["alpha", "日本語フォルダー", "ğüş"]);
    chats.push(chat("wide 🎉", &root.path().to_string_lossy(), &[]));
    let skin = builtin_skin();
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            for h in 1..=60 {
                for list in [&chats[..], &[][..]] {
                    let mut picker = Picker::new();
                    picker.open(list);
                    picker.open_folder_view(list);
                    picker.selected = list.len().saturating_sub(1);
                    let layout = layout_for(w, h, !list.is_empty());
                    let rows = render_picker(&picker, list, &skin, &[], &layout, &painter);
                    assert_eq!(rows.len(), h, "rows at {w}x{h}");
                    for row in &rows {
                        assert_eq!(text::width(&visible_text(row)), w, "width at {w}x{h}");
                    }
                }
            }
        }
    }
}

#[test]
fn ctrl_q_quits_from_folders() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha"]);
    let (mut picker, layout) = open_folders(&chats, root.path());
    assert_eq!(
        picker.handle(ctrl('q'), &chats, &layout, root.path()),
        Action::Done(Outcome::Quit)
    );
}

#[test]
fn esc_in_folders_with_no_chats_leaves() {
    let mut picker = Picker::new();
    picker.open(&[]);
    let layout = layout_for(120, 40, false);
    assert_eq!(
        picker.handle(key(KeyCode::Esc), &[], &layout, Path::new("/")),
        Action::Done(Outcome::Leave)
    );
}

#[test]
fn no_chats_footers_offer_ctrl_n_and_shell() {
    let mut picker = Picker::new();
    picker.open(&[]);
    let folders = screen_text(&picker, &[], 150, 40);
    assert!(folders.contains("esc shell"), "{folders}");
    assert!(!folders.contains("esc back"));
    let layout = layout_for(150, 40, false);
    picker.handle(ctrl('n'), &[], &layout, Path::new("/"));
    let list = screen_text(&picker, &[], 150, 40);
    assert!(list.contains("ctrl+n new chat"), "{list}");
    assert!(!list.contains("folder + enter"));
}

#[test]
fn typed_path_listing_renders_every_size_without_panic() {
    let root = tempfile::tempdir().unwrap();
    for name in ["alpha", "日本語フォルダー", "ğüş 🎉", "e\u{301}clair"] {
        std::fs::create_dir_all(root.path().join(name)).unwrap();
    }
    let chats = chats_in(root.path(), &["alpha"]);
    let skin = builtin_skin();
    let typed = format!("@folder {}{MAIN_SEPARATOR}", root.path().display());
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            for h in 1..=60 {
                let mut picker = Picker::new();
                picker.query = typed.clone();
                picker.cursor = typed.chars().count();
                picker.update_hits(&chats);
                assert_eq!(picker.folders.rows.len(), 5);
                picker.selected = 3;
                let layout = layout_for(w, h, true);
                let rows = render_picker(&picker, &chats, &skin, &[], &layout, &painter);
                assert_eq!(rows.len(), h, "rows at {w}x{h}");
                for row in &rows {
                    assert_eq!(text::width(&visible_text(row)), w, "width at {w}x{h}");
                }
            }
        }
    }
}
