use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::chats::Chat;
use crate::scene::ImageSet;
use crate::settings::Settings;
use crate::skin::builtin_skin;
use crate::term::{BOLD, ColorMode, Painter};
use crate::text;

pub(super) fn chat(title: &str, dir: &str, prompts: &[&str]) -> Chat {
    Chat {
        id: format!("{title}-0123456789"),
        dir: dir.to_string(),
        leaf: dir.rsplit(['/', '\\']).next().unwrap_or(dir).to_string(),
        ts_ms: 1_765_000_000_000,
        title: title.to_string(),
        branch: Some("main".to_string()),
        model: Some("Opus 5.5".to_string()),
        size: 2048,
        count: prompts.len(),
        prompts: prompts.iter().map(|p| p.to_string()).collect(),
        prompts_lower: prompts.iter().map(|p| p.to_lowercase()).collect(),
        transcript: std::path::PathBuf::new(),
    }
}

pub(super) fn chats_in(root: &Path, names: &[&str]) -> Vec<Chat> {
    names
        .iter()
        .map(|name| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            chat(name, &dir.to_string_lossy(), &["first prompt"])
        })
        .collect()
}

pub(super) fn sample_chats() -> Vec<Chat> {
    vec![
        chat(
            "VEE Frontend Chat",
            "D:\\git clones\\ozbul projects\\vee",
            &["any dead code on shared now?", "/clear", "ok"],
        ),
        chat(
            "日本語のチャット 🎉 ❤\u{FE0F} e\u{301}",
            "/home/u/ğüş",
            &["visual effects pass"],
        ),
        chat("(untitled)", "/tmp/x", &[]),
    ]
}

pub(super) fn key(code: KeyCode) -> Input {
    Input::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

pub(super) fn ctrl(letter: char) -> Input {
    Input::Key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL))
}

pub(super) fn truecolor() -> Painter {
    Painter::new(ColorMode::TrueColor, true)
}

pub(super) fn visible_text(line: &str) -> String {
    let mut text = String::new();
    let mut in_escape = false;
    for glyph in line.chars() {
        match (in_escape, glyph) {
            (true, 'm') => in_escape = false,
            (true, _) => {}
            (false, '\x1b') => in_escape = true,
            (false, _) => text.push(glyph),
        }
    }
    text
}

pub(super) fn open_picker(chats: &[Chat]) -> Picker {
    let mut picker = Picker::new();
    picker.update_hits(chats);
    picker
}

pub(super) fn type_text(picker: &mut Picker, typed: &str, chats: &[Chat], layout: &Layout) {
    for letter in typed.chars() {
        picker.handle(key(KeyCode::Char(letter)), chats, layout, Path::new("/"));
    }
}

pub(super) fn screen_text(picker: &Picker, chats: &[Chat], w: usize, h: usize) -> String {
    let skin = builtin_skin();
    let layout = layout_for(w, h, !chats.is_empty());
    render_picker(picker, chats, &skin, &[], &layout, &truecolor())
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn same_folder(found: Option<PathBuf>, expected: &Path) -> bool {
    let Some(found) = found else {
        return false;
    };
    std::fs::canonicalize(found).unwrap() == std::fs::canonicalize(expected).unwrap()
}

#[test]
fn starts_with_name_token() {
    assert_eq!(Picker::new().query, "@name ");
}

#[test]
fn enter_resumes_selected() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(key(KeyCode::Down), &chats, &layout, root.path());
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(
        action,
        Action::Done(Outcome::Resume {
            dir: chats[1].dir.clone(),
            id: chats[1].id.clone(),
        })
    );
}

#[test]
fn selection_wraps_both_ways() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    picker.handle(key(KeyCode::Up), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 2);
    picker.handle(key(KeyCode::Down), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 0);
    picker.handle(Input::Wheel(-1), &chats, &layout, Path::new("/"));
    assert_eq!(picker.selected, 2);
}

#[test]
fn typed_folder_starts_new_chat() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    type_text(&mut picker, &root.path().to_string_lossy(), &[], &layout);
    let action = picker.handle(key(KeyCode::Enter), &[], &layout, root.path());
    let expected = std::path::absolute(root.path()).unwrap();
    assert_eq!(
        action,
        Action::Done(Outcome::NewChat {
            dir: expected.to_string_lossy().into_owned(),
        })
    );
}

#[test]
fn resolves_quoted_tilde_and_unicode_folders() {
    let root = tempfile::tempdir().unwrap();
    for name in ["proj x", "ğüş", "with space"] {
        std::fs::create_dir_all(root.path().join(name)).unwrap();
    }
    let base = root.path().to_string_lossy().into_owned();
    let home = root.path();
    assert!(same_folder(
        resolve_folder(&format!("\"{base}/proj x\""), home),
        &root.path().join("proj x")
    ));
    assert!(same_folder(
        resolve_folder("~/ğüş", home),
        &root.path().join("ğüş")
    ));
    assert!(same_folder(
        resolve_folder(&format!("{base}{MAIN_SEPARATOR}with space"), home),
        &root.path().join("with space")
    ));
    assert!(same_folder(resolve_folder("  ~  ", home), root.path()));
    assert_eq!(resolve_folder("nope", home), None);
    assert_eq!(resolve_folder("", home), None);
}

#[test]
fn unknown_text_shows_message_and_keeps_query() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "zzzz", &chats, &layout);
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, Path::new("/"));
    assert_eq!(action, Action::Redraw);
    assert_eq!(
        picker.message.as_deref(),
        Some("no chat or folder matches \"zzzz\"")
    );
    assert_eq!(picker.query, "@name zzzz");
}

#[test]
fn gone_folder_shows_message() {
    let root = tempfile::tempdir().unwrap();
    let gone = root.path().join("gone");
    let chats = vec![chat("Gone Chat", &gone.to_string_lossy(), &["hi"])];
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "Gone", &chats, &layout);
    let action = picker.handle(key(KeyCode::Enter), &chats, &layout, root.path());
    assert_eq!(action, Action::Redraw);
    assert_eq!(
        picker.message,
        Some(format!("folder is gone: {}", gone.to_string_lossy()))
    );
    assert_eq!(picker.query, "@name ");
    assert_eq!(picker.hits.len(), 1);
}

#[test]
fn double_click_resumes() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let layout = layout_for(120, 40, true);
    let area = layout.list_area();
    let click = Input::Click {
        col: (area.x + 5) as u16,
        row: (area.y + 1) as u16,
    };

    let mut picker = open_picker(&chats);
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(picker.selected, 1);
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Done(Outcome::Resume {
            dir: chats[1].dir.clone(),
            id: chats[1].id.clone(),
        })
    );

    let mut slow = open_picker(&chats);
    slow.handle(click, &chats, &layout, root.path());
    slow.last_click = Instant::now()
        .checked_sub(Duration::from_millis(500))
        .map(|at| (at, 1));
    assert_eq!(
        slow.handle(click, &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(slow.selected, 1);
}

#[test]
fn ctrl_q_quits_from_the_chat_list() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(
        picker.handle(ctrl('q'), &chats, &layout, Path::new("/")),
        Action::Done(Outcome::Quit)
    );
}

#[test]
fn esc_and_ctrl_c_leave() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(
        picker.handle(key(KeyCode::Esc), &chats, &layout, Path::new("/")),
        Action::Done(Outcome::Leave)
    );
    assert_eq!(
        picker.handle(ctrl('c'), &chats, &layout, Path::new("/")),
        Action::Done(Outcome::Leave)
    );
}

#[test]
fn ctrl_o_opens_settings_and_f1_opens_status() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(
        picker.handle(key(KeyCode::F(1)), &chats, &layout, Path::new("/")),
        Action::OpenStatus
    );
    assert_eq!(
        picker.handle(ctrl('o'), &chats, &layout, Path::new("/")),
        Action::OpenSettings
    );
}

#[test]
fn ctrl_a_toggles_animations() {
    let chats = sample_chats();
    let layout = layout_for(160, 40, true);
    let mut picker = open_picker(&chats);
    picker.has_animations = true;
    assert!(screen_text(&picker, &chats, 160, 40).contains("animations on"));
    assert_eq!(
        picker.handle(ctrl('a'), &chats, &layout, Path::new("/")),
        Action::Redraw
    );
    assert!(!picker.has_animations);
    assert!(screen_text(&picker, &chats, 160, 40).contains("animations off"));
}

#[test]
fn edits_query_with_cursor_keys() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "vex", &chats, &layout);
    picker.handle(key(KeyCode::Backspace), &chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Left), &chats, &layout, Path::new("/"));
    type_text(&mut picker, "e", &chats, &layout);
    assert_eq!(picker.query, "@name vee");
    picker.handle(key(KeyCode::Home), &chats, &layout, Path::new("/"));
    picker.handle(key(KeyCode::Delete), &chats, &layout, Path::new("/"));
    assert_eq!(picker.query, "name vee");
    picker.handle(key(KeyCode::End), &chats, &layout, Path::new("/"));
    type_text(&mut picker, "ğ", &chats, &layout);
    assert_eq!(picker.query, "name veeğ");
    assert_eq!(picker.cursor, picker.query.chars().count());
}

#[test]
fn altgr_backslash_types_text() {
    let layout = layout_for(120, 40, false);
    let mut picker = open_picker(&[]);
    let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let backslash = Input::Key(KeyEvent::new(KeyCode::Char('\\'), altgr));
    picker.handle(backslash, &[], &layout, Path::new("/"));
    assert_eq!(picker.query, "@name \\");
}

#[test]
fn search_runs_on_every_query_change() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(picker.hits.len(), 3);
    type_text(&mut picker, "vee", &chats, &layout);
    assert_eq!(picker.hits.len(), 1);
    assert_eq!(picker.hits[0].index, 0);
    for _ in 0..3 {
        picker.handle(key(KeyCode::Backspace), &chats, &layout, Path::new("/"));
    }
    assert_eq!(picker.hits.len(), 3);
}

#[test]
fn scope_line_follows_query() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert!(screen_text(&picker, &chats, 120, 40).contains("name search enabled"));
    type_text(&mut picker, " @prompt", &chats, &layout);
    assert!(
        screen_text(&picker, &chats, 120, 40)
            .contains("name search enabled · prompt search enabled")
    );
}

#[test]
fn matched_prompt_shows_in_details() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "effects @prompt", &chats, &layout);
    let screen = screen_text(&picker, &chats, 120, 40);
    assert!(screen.contains("MATCHED PROMPT"));
    assert!(screen.contains("visual effects pass"));
}

#[test]
fn renders_every_size_from_1x1_to_220x60_without_panic() {
    let skin = builtin_skin();
    let chats = sample_chats();
    let images = ImageSet::default();
    let today = jiff::civil::date(2026, 12, 18);
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            let header = header_lines(&chats, &skin, &images, &painter, w, "Baran", 14, today);
            let empty_header = header_lines(&[], &skin, &images, &painter, w, "Baran", 3, today);
            for h in 1..=60 {
                for (list, lines) in [(&chats[..], &header), (&[][..], &empty_header)] {
                    let mut picker = open_picker(list);
                    picker.selected = list.len().saturating_sub(1);
                    picker.message = (h % 2 == 0).then(|| "folder is gone: 日本".to_string());
                    let layout = layout_for(w, h, !list.is_empty());
                    let layout = match picker.message {
                        Some(_) => layout.with_message_row(),
                        None => layout,
                    };
                    let rows = render_picker(&picker, list, &skin, lines, &layout, &painter);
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
fn narrow_moves_details_below() {
    let narrow = layout_for(99, 40, true);
    let below = narrow.details.expect("details at 99x40");
    assert!(below.y >= narrow.list.y + narrow.list.h);
    assert_eq!(below.x, narrow.list.x);

    let wide = layout_for(100, 40, true);
    let right = wide.details.expect("details at 100x40");
    assert!(right.x >= wide.list.x + wide.list.w);
    assert_eq!(right.y, wide.list.y);
    assert_eq!(right.w, 40);

    assert!(layout_for(120, 15, true).details.is_none());
    assert!(layout_for(120, 40, false).details.is_none());
}

#[test]
fn header_only_on_tall_terminals() {
    assert!(layout_for(120, 30, true).header.is_some());
    assert!(layout_for(120, 29, true).header.is_none());
}

#[test]
fn no_chats_mode_labels() {
    let picker = open_picker(&[]);
    let screen = screen_text(&picker, &[], 120, 40);
    assert!(screen.contains("NEW CHAT"));
    assert!(screen.contains("NO CHATS YET"));
    assert!(screen.contains("type a folder path, like "));
}

#[test]
fn chat_list_labels_and_count() {
    let chats = sample_chats();
    let screen = screen_text(&open_picker(&chats), &chats, 120, 40);
    assert!(screen.contains("SEARCH"));
    assert!(screen.contains("RECENT CHATS"));
    assert!(screen.contains("DETAILS"));
    assert!(screen.contains("3/3"));
    assert!(screen.contains("▶"));
    assert!(screen.contains("search chats, or type a folder for a new one"));
    assert!(screen.contains("F1 status"));
    assert!(screen.contains("ctrl+o settings"));
}

#[test]
fn ascii_terminals_get_ascii_glyphs_and_keep_letters() {
    let skin = builtin_skin();
    let chats = sample_chats();
    let painter = Painter::new(ColorMode::Palette16, false);
    let today = jiff::civil::date(2026, 12, 18);
    let header = header_lines(
        &chats,
        &skin,
        &ImageSet::default(),
        &painter,
        116,
        "Baran",
        9,
        today,
    );
    let mut picker = open_picker(&chats);
    picker.message = Some("folder is gone: x".to_string());
    let layout = layout_for(120, 40, true).with_message_row();
    for row in render_picker(&picker, &chats, &skin, &header, &layout, &painter) {
        let text = visible_text(&row);
        let is_ascii_or_letter = |glyph: char| glyph.is_ascii() || glyph.is_alphanumeric();
        assert!(text.chars().all(is_ascii_or_letter), "{row:?}");
    }
}

#[test]
fn footer_is_framed_with_the_message_inside() {
    let chats = sample_chats();
    let skin = builtin_skin();
    let painter = truecolor();
    let layout = layout_for(120, 40, true);
    assert_eq!(
        layout.footer,
        Rect {
            x: 0,
            y: 37,
            w: 120,
            h: 3
        }
    );
    let rows = render_picker(&open_picker(&chats), &chats, &skin, &[], &layout, &painter);
    assert!(rows[37].contains(&painter.fg(skin.colors.border_footer)));
    assert!(visible_text(&rows[37]).starts_with("╭"));
    assert!(visible_text(&rows[38]).contains("esc shell"));
    assert!(visible_text(&rows[39]).starts_with("╰"));

    let mut picker = open_picker(&chats);
    picker.message = Some("folder is gone: D:\\x".to_string());
    let layout = layout.with_message_row();
    assert_eq!(
        layout.footer,
        Rect {
            x: 0,
            y: 36,
            w: 120,
            h: 4
        }
    );
    let rows = render_picker(&picker, &chats, &skin, &[], &layout, &painter);
    let texts: Vec<String> = rows.iter().map(|row| visible_text(row)).collect();
    assert!(texts[36].starts_with("╭"));
    assert!(texts[37].starts_with("│ ✖ folder is gone: D:\\x"));
    assert!(texts[38].contains("esc shell"));
    assert!(texts[39].starts_with("╰"));
}

#[test]
fn small_terminals_keep_a_plain_footer_row() {
    let chats = sample_chats();
    let mut picker = open_picker(&chats);
    picker.message = Some("oops".to_string());
    let layout = layout_for(30, 8, true).with_message_row();
    assert_eq!(layout.mode, Mode::Plain);
    assert_eq!(
        layout.find_hints_row(),
        Rect {
            x: 0,
            y: 7,
            w: 30,
            h: 1
        }
    );
    let rows = render_picker(&picker, &chats, &builtin_skin(), &[], &layout, &truecolor());
    assert!(visible_text(&rows[6]).contains("✖ oops"));
    assert!(visible_text(&rows[7]).contains("resume"));
}

#[test]
fn labels_use_today_colors() {
    let skin = builtin_skin();
    let painter = truecolor();
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let screen =
        render_picker(&open_picker(&chats), &chats, &skin, &[], &layout, &painter).join("\n");
    let pink = format!("{}{BOLD}", painter.fg(skin.colors.accent));
    let cyan = format!("{}{BOLD}", painter.fg(skin.colors.label));
    assert!(screen.contains(&format!("{pink} SEARCH ")));
    assert!(screen.contains(&format!("{pink} RECENT CHATS ")));
    assert!(screen.contains(&format!("{cyan} DETAILS ")));

    let empty_layout = layout_for(120, 40, false);
    let empty =
        render_picker(&open_picker(&[]), &[], &skin, &[], &empty_layout, &painter).join("\n");
    assert!(empty.contains(&format!("{pink} NEW CHAT ")));
    assert!(empty.contains(&format!("{pink} NO CHATS YET ")));
}

#[test]
fn query_is_cyan_bold() {
    let skin = builtin_skin();
    let painter = truecolor();
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let screen =
        render_picker(&open_picker(&chats), &chats, &skin, &[], &layout, &painter).join("\n");
    assert!(screen.contains(&format!("{}{BOLD}@name ", painter.fg(skin.colors.pointer))));
}

#[test]
fn matched_letters_are_highlighted_in_list_rows() {
    let skin = builtin_skin();
    let painter = truecolor();
    let chats = vec![
        chat("Alpha chat", "/x/a", &["chat about alpha"]),
        chat("Beta chat", "/x/b", &["chat about beta"]),
    ];
    let layout = layout_for(120, 15, true);
    let mut picker = open_picker(&chats);
    type_text(&mut picker, "chat", &chats, &layout);
    let screen = render_picker(&picker, &chats, &skin, &[], &layout, &painter).join("\n");
    assert!(screen.contains(&format!("{}{BOLD}chat", painter.fg(skin.colors.pointer))));
    assert!(screen.contains(&format!("{}{BOLD}chat", painter.fg(skin.colors.accent))));

    let mut prompt_only = open_picker(&chats);
    type_text(&mut prompt_only, "@prompt about", &chats, &layout);
    assert_eq!(prompt_only.hits.len(), 2);
    let rows = render_picker(&prompt_only, &chats, &skin, &[], &layout, &painter);
    let area = layout.list_area();
    let mark = format!("{}{BOLD}", painter.fg(skin.colors.accent));
    for row in &rows[area.y..area.y + area.h] {
        assert!(!row.contains(&mark), "{row:?}");
    }
}

#[test]
fn a_query_edit_forgets_the_last_click() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let layout = layout_for(120, 40, true);
    let area = layout.list_area();
    let click = Input::Click {
        col: (area.x + 5) as u16,
        row: (area.y + 1) as u16,
    };
    let mut picker = open_picker(&chats);
    picker.handle(click, &chats, &layout, root.path());
    type_text(&mut picker, " ", &chats, &layout);
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Redraw
    );
    assert_eq!(picker.selected, 1);
}

#[test]
fn resetting_the_query_forgets_the_last_click() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta", "gamma"]);
    let layout = layout_for(120, 40, true);
    let area = layout.list_area();
    let click = Input::Click {
        col: (area.x + 5) as u16,
        row: (area.y + 1) as u16,
    };
    let mut picker = open_picker(&chats);
    picker.handle(click, &chats, &layout, root.path());
    picker.toggle_folder_view(&chats);
    picker.toggle_folder_view(&chats);
    assert_eq!(
        picker.handle(click, &chats, &layout, root.path()),
        Action::Redraw
    );
}

#[test]
fn header_shows_title_greeting_and_stats() {
    let skin = builtin_skin();
    let mut chats = sample_chats();
    chats[0].leaf = "vee".to_string();
    chats[1].leaf = "vee".to_string();
    let today = jiff::civil::date(2026, 12, 18);
    let painter = truecolor();
    let lines = header_lines(
        &chats,
        &skin,
        &ImageSet::default(),
        &painter,
        168,
        "Baran",
        14,
        today,
    );
    assert_eq!(lines.len(), 8);
    let text: Vec<String> = lines.iter().map(|line| visible_text(line)).collect();
    assert!(text[2].contains("C L A U D E"));
    assert!(text[4].contains("good afternoon, Baran"));
    assert!(text[5].contains("3 chats  ·  0 today  ·  most active: vee"));
    assert!(text[4].contains("Barandev"));
    for line in &text {
        assert!(text::width(line) <= 168);
    }

    let empty = header_lines(
        &[],
        &skin,
        &ImageSet::default(),
        &painter,
        168,
        "Baran",
        14,
        today,
    );
    assert!(visible_text(&empty[5]).contains("no chats yet"));
}

#[test]
fn header_thumbnail_hides_the_title() {
    let skin = builtin_skin();
    let mut untitled = builtin_skin();
    untitled
        .layers
        .retain(|layer| !matches!(layer, crate::skin::Layer::Title { .. }));
    let painter = truecolor();
    let today = jiff::civil::date(2026, 12, 18);
    let images = ImageSet::default();
    let with_title = header_lines(&[], &skin, &images, &painter, 120, "x", 9, today);
    let without_title = header_lines(&[], &untitled, &images, &painter, 120, "x", 9, today);
    assert_eq!(with_title, without_title);
}

fn open_popup(chats: &[Chat], typed: &str) -> (Picker, Layout) {
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(chats);
    type_text(&mut picker, typed, chats, &layout);
    (picker, layout)
}

fn fresh_query_popup(chats: &[Chat]) -> (Picker, Layout) {
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(chats);
    picker.query = String::new();
    picker.cursor = 0;
    type_text(&mut picker, "@", chats, &layout);
    (picker, layout)
}

fn press(picker: &mut Picker, code: KeyCode, chats: &[Chat], layout: &Layout) -> Action {
    picker.handle(key(code), chats, layout, Path::new("/"))
}

#[test]
fn typing_at_opens_the_popup_and_typing_filters_it() {
    let chats = sample_chats();
    let (mut picker, layout) = fresh_query_popup(&chats);
    assert_eq!(picker.suggestions.as_ref().map(|s| s.items.len()), Some(3));
    type_text(&mut picker, "pr", &chats, &layout);
    assert_eq!(picker.suggestions.as_ref().map(|s| s.items.len()), Some(1));
    type_text(&mut picker, "x", &chats, &layout);
    assert!(picker.suggestions.is_none());
}

#[test]
fn enter_accepts_suggestion_instead_of_resuming() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (mut picker, layout) = open_popup(&chats, "@p");
    let action = press(&mut picker, KeyCode::Enter, &chats, &layout);
    assert_eq!(action, Action::Redraw);
    assert_eq!(picker.query, "@name @prompt ");
    assert_eq!(picker.cursor, 14);
    assert!(picker.suggestions.is_none());
}

#[test]
fn enter_resumes_again_once_the_popup_is_closed() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["alpha", "beta"]);
    let (mut picker, layout) = open_popup(&chats, "@p");
    press(&mut picker, KeyCode::Enter, &chats, &layout);
    picker.query = "@name ".to_string();
    picker.cursor = 6;
    picker.update_hits(&chats);
    let action = press(&mut picker, KeyCode::Enter, &chats, &layout);
    assert!(matches!(action, Action::Done(Outcome::Resume { .. })));
}

#[test]
fn tab_accepts() {
    let chats = sample_chats();
    let (mut picker, layout) = open_popup(&chats, "@pr");
    press(&mut picker, KeyCode::Tab, &chats, &layout);
    assert_eq!(picker.query, "@name @prompt ");
    assert_eq!(picker.cursor, 14);
    assert!(picker.suggestions.is_none());
}

#[test]
fn tab_does_nothing_without_a_popup() {
    let chats = sample_chats();
    let layout = layout_for(120, 40, true);
    let mut picker = open_picker(&chats);
    assert_eq!(
        press(&mut picker, KeyCode::Tab, &chats, &layout),
        Action::None
    );
    assert_eq!(picker.query, "@name ");
}

#[test]
fn esc_closes_popup_then_leaves() {
    let chats = sample_chats();
    let (mut picker, layout) = open_popup(&chats, "@p");
    assert_eq!(
        press(&mut picker, KeyCode::Esc, &chats, &layout),
        Action::Redraw
    );
    assert!(picker.suggestions.is_none());
    assert_eq!(picker.query, "@name @p");
    press(&mut picker, KeyCode::Left, &chats, &layout);
    press(&mut picker, KeyCode::Right, &chats, &layout);
    assert!(picker.suggestions.is_none());
    type_text(&mut picker, "r", &chats, &layout);
    assert!(picker.suggestions.is_some());
    press(&mut picker, KeyCode::Esc, &chats, &layout);
    assert_eq!(
        press(&mut picker, KeyCode::Esc, &chats, &layout),
        Action::Done(Outcome::Leave)
    );
}

#[test]
fn up_down_move_inside_popup() {
    let chats = sample_chats();
    let (mut picker, layout) = fresh_query_popup(&chats);
    let selected_chat = picker.selected;
    let selected_item = |picker: &Picker| picker.suggestions.as_ref().unwrap().selected;
    assert_eq!(selected_item(&picker), 0);
    press(&mut picker, KeyCode::Down, &chats, &layout);
    assert_eq!(selected_item(&picker), 1);
    press(&mut picker, KeyCode::Down, &chats, &layout);
    assert_eq!(selected_item(&picker), 2);
    press(&mut picker, KeyCode::Down, &chats, &layout);
    assert_eq!(selected_item(&picker), 0);
    press(&mut picker, KeyCode::Up, &chats, &layout);
    assert_eq!(selected_item(&picker), 2);
    press(&mut picker, KeyCode::Up, &chats, &layout);
    assert_eq!(selected_item(&picker), 1);
    assert_eq!(picker.selected, selected_chat);
    press(&mut picker, KeyCode::Tab, &chats, &layout);
    assert_eq!(picker.query, "@prompt ");
}

#[test]
fn click_on_suggestion_accepts() {
    let chats = sample_chats();
    let (mut picker, layout) = fresh_query_popup(&chats);
    let screen = screen_text(&picker, &chats, 120, 40);
    let (row, line) = screen
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("match words in your prompts"))
        .unwrap();
    let col = text::width(&line[..line.find("@prompt").unwrap()]);
    let click = Input::Click {
        col: col as u16,
        row: row as u16,
    };
    picker.handle(click, &chats, &layout, Path::new("/"));
    assert_eq!(picker.query, "@prompt ");
    assert!(picker.suggestions.is_none());
}

#[test]
fn click_outside_the_popup_leaves_it_open_and_the_list_alone() {
    let chats = sample_chats();
    let (mut picker, layout) = fresh_query_popup(&chats);
    let list = layout.list_area();
    picker.handle(
        Input::Click {
            col: (layout.w - 2) as u16,
            row: (list.y + 1) as u16,
        },
        &chats,
        &layout,
        Path::new("/"),
    );
    assert_eq!(picker.query, "@");
}

#[test]
fn popup_renders_under_search_box() {
    let chats = sample_chats();
    let (picker, _) = open_popup(&chats, "@p");
    let screen = screen_text(&picker, &chats, 120, 40);
    let lines: Vec<&str> = screen.lines().collect();
    let search_row = lines.iter().position(|line| line.contains('›')).unwrap();
    let hint_row = lines
        .iter()
        .position(|line| line.contains("@prompt  match words in your prompts"))
        .unwrap();
    assert_eq!(hint_row, search_row + 3);
    assert!(lines[hint_row - 1].contains('╭'));
    assert!(lines[hint_row + 1].contains('╰'));
    assert!(!screen.contains("match chat titles and folders"));
    assert!(screen.contains("DETAILS"));
}

#[test]
fn popup_is_left_aligned_with_the_word_and_clamped_to_the_screen() {
    let chats = sample_chats();
    let (picker, _) = open_popup(&chats, "@p");
    let screen = screen_text(&picker, &chats, 120, 40);
    let lines: Vec<&str> = screen.lines().collect();
    let search_line = lines.iter().find(|line| line.contains('›')).unwrap();
    let word_col = text::width(&search_line[..search_line.rfind('@').unwrap()]);
    let hint_row = lines
        .iter()
        .position(|line| line.contains("@prompt  match"))
        .unwrap();
    let top_line = lines[hint_row - 1];
    assert_eq!(
        text::width(&top_line[..top_line.find('╭').unwrap()]) + 2,
        word_col
    );

    let mut narrow = open_picker(&chats);
    let layout = layout_for(24, 20, true);
    type_text(&mut narrow, "x x x x x x x @p", &chats, &layout);
    let rows = screen_text(&narrow, &chats, 24, 20);
    for line in rows.lines() {
        assert_eq!(text::width(line), 24);
    }
}

#[test]
fn popup_shows_ascii_in_a_plain_terminal() {
    let chats = sample_chats();
    let (picker, layout) = open_popup(&chats, "@p");
    let painter = Painter::new(ColorMode::Palette16, false);
    let rows = render_picker(&picker, &chats, &builtin_skin(), &[], &layout, &painter);
    let text: String = rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("@prompt  match words in your prompts"));
    assert!(!text.contains('╭'));
    let popup_row = text
        .lines()
        .find(|line| line.contains("@prompt  match"))
        .unwrap();
    assert!(popup_row.contains('|'));
}

#[test]
fn enter_resumes_when_the_popup_does_not_fit() {
    let root = tempfile::tempdir().unwrap();
    let chats = chats_in(root.path(), &["a@b"]);
    let mut picker = open_picker(&chats);
    let tiny = layout_for(19, 10, true);
    type_text(&mut picker, "@", &chats, &tiny);
    assert!(picker.suggestions.is_some());
    let action = press(&mut picker, KeyCode::Enter, &chats, &tiny);
    assert!(matches!(action, Action::Done(Outcome::Resume { .. })));
}

#[test]
fn renders_every_size_with_the_popup_open() {
    let skin = builtin_skin();
    let chats = sample_chats();
    let images = ImageSet::default();
    let today = jiff::civil::date(2026, 12, 18);
    for (painter, step) in [
        (truecolor(), 1),
        (Painter::new(ColorMode::Palette16, false), 3),
    ] {
        for w in (1..=220).step_by(step) {
            let header = header_lines(&chats, &skin, &images, &painter, w, "Baran", 14, today);
            for h in 1..=60 {
                for query in ["@", "@name x @p", "日本語 @"] {
                    let mut picker = open_picker(&chats);
                    picker.query = query.to_string();
                    picker.cursor = query.chars().count();
                    picker.update_hits(&chats);
                    picker.message = (h % 2 == 0).then(|| "folder is gone".to_string());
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
}

#[test]
fn stray_fragments_hide_while_the_popup_is_open() {
    let chats = sample_chats();
    let (mut picker, layout) = open_popup(&chats, "visual @pr");
    let open = screen_text(&picker, &chats, 120, 40);
    assert!(!open.contains("name search"));
    assert!(!open.contains("RECENT"));
    press(&mut picker, KeyCode::Esc, &chats, &layout);
    let closed = screen_text(&picker, &chats, 120, 40);
    assert!(closed.contains("name search enabled"));
    assert!(closed.contains("RECENT CHATS"));
}

#[test]
fn ctrl_a_save_failure_is_reported_once_in_the_picker() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let mut picker = Picker::new();
    let mut settings = Settings::default();
    panels::save_animations_change(&mut picker, &mut settings, &blocked);
    assert_eq!(picker.message, None);
    picker.has_animations = false;
    panels::save_animations_change(&mut picker, &mut settings, &blocked);
    let message = picker.message.take().unwrap();
    assert!(message.starts_with("claude-launcher: could not save settings to "));
    assert!(!settings.animations);
    panels::save_animations_change(&mut picker, &mut settings, &blocked);
    assert_eq!(picker.message, None);
}

#[test]
fn ctrl_a_change_is_saved_once_it_happens() {
    let root = tempfile::tempdir().unwrap();
    let mut picker = Picker::new();
    let mut settings = Settings::default();
    picker.has_animations = false;
    panels::save_animations_change(&mut picker, &mut settings, root.path());
    assert_eq!(picker.message, None);
    let claude = tempfile::tempdir().unwrap();
    assert!(!Settings::load(root.path(), claude.path()).animations);
}

#[test]
fn footer_hints_fit_every_width_and_drop_status_before_settings() {
    for width in 1..=200 {
        let hints = hints::pick_hints(false, true, true, width);
        let used: usize = hints
            .iter()
            .map(|hint| crate::text::width(hint.key) + 1 + crate::text::width(&hint.action))
            .sum::<usize>()
            + 3 * hints.len().saturating_sub(1);
        assert!(hints.is_empty() || used < width, "{width}");
        let has_key = |key: &str| hints.iter().any(|hint| hint.key == key);
        assert!(!has_key("F1") || has_key("ctrl+o"), "{width}");
        assert!(!has_key("ctrl+o") || has_key("esc"), "{width}");
    }
    let wide = hints::pick_hints(false, true, true, 200);
    assert!(wide.iter().any(|hint| hint.key == "ctrl+o"));
}

#[test]
fn header_joins_title_lines_with_a_space() {
    let mut skin = builtin_skin();
    skin.text.title = "CLAUDE\nLAUNCHER".to_string();
    let lines = header_lines(
        &sample_chats(),
        &skin,
        &ImageSet::default(),
        &truecolor(),
        168,
        "Baran",
        14,
        jiff::civil::date(2026, 12, 18),
    );
    let text: Vec<String> = lines.iter().map(|line| visible_text(line)).collect();
    assert!(
        text.iter()
            .any(|line| line.contains("C L A U D E   L A U N C H E R")),
        "{text:?}"
    );
}
