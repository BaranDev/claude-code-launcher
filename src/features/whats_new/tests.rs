use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::whats_new::*;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::updates::changelog::{Release, Section};

fn visible_text(line: &str) -> String {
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

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn page(releases: Vec<Release>, can_update: bool) -> WhatsNewPage {
    WhatsNewPage {
        title: "What's new in claude-launcher 1.0.3".to_string(),
        releases,
        can_update,
        error: None,
    }
}

fn sample_release() -> Release {
    Release {
        version: "1.0.3".to_string(),
        sections: vec![Section {
            title: None,
            items: vec![
                "- Unicode borders now show in Windows Terminal".to_string(),
                "- A second change".to_string(),
            ],
        }],
    }
}

fn page_text(page: &WhatsNewPage, painter: &Painter) -> String {
    let colors = builtin_skin().colors;
    render_whats_new(page, 0, (100, 30), &colors, painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn decides_when_to_show_whats_new() {
    assert_eq!(decide_whats_new("", false, "1.0.3"), WhatsNewNeed::Skip);
    assert_eq!(
        decide_whats_new("", true, "1.0.3"),
        WhatsNewNeed::OnlyCurrent
    );
    assert_eq!(
        decide_whats_new("1.0.1", true, "1.0.3"),
        WhatsNewNeed::Since("1.0.1".into())
    );
    assert_eq!(decide_whats_new("1.0.3", true, "1.0.3"), WhatsNewNeed::Skip);
    assert_eq!(decide_whats_new("9.0.0", true, "1.0.3"), WhatsNewNeed::Skip);
    assert_eq!(
        decide_whats_new("junk", true, "1.0.3"),
        WhatsNewNeed::OnlyCurrent
    );
}

#[test]
fn page_lists_versions_and_bullets() {
    let painter = Painter::new(ColorMode::Palette16, false);
    let text = page_text(&page(vec![sample_release()], false), &painter);
    assert!(
        text.contains("What's new in claude-launcher 1.0.3"),
        "{text}"
    );
    assert!(text.contains("1.0.3"), "{text}");
    assert!(text.contains("Unicode borders now show"), "{text}");
    assert!(text.contains("A second change"), "{text}");
}

#[test]
fn empty_page_links_to_releases() {
    let painter = Painter::new(ColorMode::Palette16, false);
    let text = page_text(&page(Vec::new(), false), &painter);
    assert!(text.contains("See every release at"), "{text}");
    assert!(
        text.contains("https://github.com/BaranDev/claude-code-launcher/releases"),
        "{text}"
    );
}

#[test]
fn page_is_ascii_in_ascii_mode() {
    let painter = Painter::new(ColorMode::TrueColor, false);
    let text = page_text(&page(vec![sample_release()], true), &painter);
    let is_ascii_or_letter = |glyph: char| glyph.is_ascii() || glyph.is_alphanumeric();
    for row in text.lines() {
        assert!(row.chars().all(is_ascii_or_letter), "{row:?}");
    }
}

#[test]
fn update_button_shows_only_when_updating_is_possible() {
    let painter = Painter::new(ColorMode::Palette16, true);
    let with = page_text(&page(vec![sample_release()], true), &painter);
    let without = page_text(&page(vec![sample_release()], false), &painter);
    assert!(with.contains(" U  update"), "{with}");
    assert!(!without.contains(" U "), "{without}");
}

#[test]
fn keys_scroll_close_and_update() {
    let mut scroll = 0;
    let update = page(Vec::new(), true);
    let plain = page(Vec::new(), false);
    assert_eq!(
        handle_whats_new_key(&update, &mut scroll, key(KeyCode::Down)),
        WhatsNewStep::Redraw
    );
    assert_eq!(scroll, 1);
    assert_eq!(
        handle_whats_new_key(&update, &mut scroll, key(KeyCode::PageDown)),
        WhatsNewStep::Redraw
    );
    assert_eq!(scroll, 11);
    handle_whats_new_key(&update, &mut scroll, key(KeyCode::PageUp));
    handle_whats_new_key(&update, &mut scroll, key(KeyCode::Up));
    assert_eq!(scroll, 0);
    assert_eq!(
        handle_whats_new_key(&update, &mut scroll, key(KeyCode::Esc)),
        WhatsNewStep::Close
    );
    assert_eq!(
        handle_whats_new_key(&update, &mut scroll, key(KeyCode::Enter)),
        WhatsNewStep::Close
    );
    assert_eq!(
        handle_whats_new_key(&update, &mut scroll, key(KeyCode::Char('u'))),
        WhatsNewStep::Update
    );
    assert_eq!(
        handle_whats_new_key(&plain, &mut scroll, key(KeyCode::Char('u'))),
        WhatsNewStep::Stay
    );
}

#[test]
fn clicking_the_update_button_updates() {
    let painter = Painter::new(ColorMode::Palette16, true);
    let colors = builtin_skin().colors;
    let size = (100, 30);
    let update = page(vec![sample_release()], true);
    let placed = place_whats_new_box(&update, 0, size, &colors, &painter);
    let row = (placed.top + placed.rows.len() - 2) as u16;
    let col = (placed.left + 5) as u16;
    assert_eq!(
        handle_whats_new_click(&update, size, 0, col, row, &colors, &painter),
        WhatsNewStep::Update
    );
    assert_eq!(
        handle_whats_new_click(&update, size, 0, col, row - 1, &colors, &painter),
        WhatsNewStep::Stay
    );
    let plain = page(vec![sample_release()], false);
    assert_eq!(
        handle_whats_new_click(&plain, size, 0, col, row, &colors, &painter),
        WhatsNewStep::Stay
    );
}

#[test]
fn small_terminals_get_a_short_message() {
    let painter = Painter::new(ColorMode::Palette16, true);
    let colors = builtin_skin().colors;
    let rows = render_whats_new(&page(Vec::new(), false), 0, (20, 5), &colors, &painter);
    assert_eq!(rows.len(), 1);
    assert!(visible_text(&rows[0]).contains("terminal too small"));
}

#[test]
fn page_picks_the_releases_the_need_asks_for() {
    let fixture = "# Changelog\n\n## 3.0.0\n- c\n\n## 2.0.0\n- b\n\n## 1.0.0\n- a\n";
    let releases = crate::updates::changelog::parse_changelog(fixture);
    let versions = |after: Option<&str>| -> Vec<String> {
        crate::updates::changelog::pick_releases(&releases, after, "3.0.0")
            .into_iter()
            .map(|release| release.version)
            .collect()
    };
    assert_eq!(versions(None), ["3.0.0"]);
    assert_eq!(versions(Some("1.0.0")), ["3.0.0", "2.0.0"]);
    let page = build_whats_new_page(&WhatsNewNeed::OnlyCurrent, "3.0.0", false);
    assert_eq!(page.title, "What's new in claude-launcher 3.0.0");
}

#[test]
fn clicking_the_rendered_update_label_updates() {
    let painter = Painter::new(ColorMode::Palette16, true);
    let colors = builtin_skin().colors;
    let size = (100, 30);
    let update = page(vec![sample_release()], true);
    let placed = place_whats_new_box(&update, 0, size, &colors, &painter);
    let (row, text) = placed
        .rows
        .iter()
        .enumerate()
        .map(|(index, line)| (index, visible_text(line)))
        .find(|(_, text)| text.contains(" U  update"))
        .unwrap();
    let column = text[..text.find("update").unwrap()].chars().count();
    let click = |offset: usize| {
        handle_whats_new_click(
            &update,
            size,
            0,
            (placed.left + column + offset) as u16,
            (placed.top + row) as u16,
            &colors,
            &painter,
        )
    };
    assert_eq!(click(0), WhatsNewStep::Update);
    assert_eq!(click("update".len() - 1), WhatsNewStep::Update);
}

#[test]
fn an_empty_page_shows_the_link_and_the_error_line() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let mut empty = page(Vec::new(), false);
    empty.error = Some("offline".to_string());
    let text = page_text(&empty, &painter);
    assert!(text.contains("See every release at"));
    assert!(text.contains("Could not load the changelog (offline)."));
}
