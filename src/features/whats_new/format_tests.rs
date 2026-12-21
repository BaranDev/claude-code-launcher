use crate::features::panel::Rows;
use crate::features::whats_new::format::push_release_body;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::updates::changelog::{EMBEDDED_CHANGELOG, Release, Section, parse_changelog};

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
    text.trim_end().to_string()
}

fn release_rows(release: &Release, painter: &Painter, columns: usize) -> Vec<String> {
    let colors = builtin_skin().colors;
    let mut rows = Rows::new(painter, &colors, columns);
    rows.push_heading(&release.version);
    push_release_body(&mut rows, painter, &colors, release);
    rows.into_lines()
        .iter()
        .map(|line| visible_text(line))
        .collect()
}

fn release_with(sections: Vec<Section>) -> Release {
    Release {
        version: "2.0.0".to_string(),
        sections,
    }
}

fn section(title: Option<&str>, items: &[&str]) -> Section {
    Section {
        title: title.map(str::to_string),
        items: items.iter().map(|item| item.to_string()).collect(),
    }
}

fn embedded_release(version: &str) -> Release {
    parse_changelog(EMBEDDED_CHANGELOG)
        .into_iter()
        .find(|release| release.version == version)
        .expect("embedded release")
}

#[test]
fn old_release_renders_plain_bullets_as_before() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![section(
        None,
        &[
            "- Unicode borders now show",
            "- A second change",
            "a plain note",
        ],
    )]);
    assert_eq!(
        release_rows(&release, &painter, 100),
        [
            "2.0.0",
            "- Unicode borders now show",
            "- A second change",
            "a plain note"
        ]
    );
}

#[test]
fn highlights_render_without_a_marker_under_a_star_header() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![section(
        Some("Highlights"),
        &["**Every chat shows** in the list now"],
    )]);
    let rows = release_rows(&release, &painter, 100);
    assert_eq!(rows[1], "");
    assert_eq!(rows[2], "★ HIGHLIGHTS");
    assert_eq!(rows[3], "Every chat shows in the list now");
}

#[test]
fn new_and_fixes_items_keep_the_bullet() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![
        section(Some("New"), &["- Star a chat"]),
        section(Some("Fixes"), &["- The tab title is back"]),
    ]);
    let rows = release_rows(&release, &painter, 100);
    assert!(rows.contains(&"✦ NEW".to_string()), "{rows:?}");
    assert!(rows.contains(&"- Star a chat".to_string()), "{rows:?}");
    assert!(rows.contains(&"✔ FIXES".to_string()), "{rows:?}");
    assert!(
        rows.contains(&"- The tab title is back".to_string()),
        "{rows:?}"
    );
}

#[test]
fn other_titles_get_the_arrow_header() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![section(Some("Notes"), &["- Something"])]);
    let rows = release_rows(&release, &painter, 100);
    assert!(rows.contains(&"▸ NOTES".to_string()), "{rows:?}");
}

#[test]
fn new_keys_strip_only_appears_with_a_keys_section() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let without = release_with(vec![section(Some("New"), &["- Star a chat"])]);
    assert!(
        !release_rows(&without, &painter, 100)
            .iter()
            .any(|row| row.contains("NEW KEYS"))
    );
    let with = release_with(vec![
        section(Some("New"), &["- Star a chat"]),
        section(
            Some("Keys"),
            &["`Ctrl+F` favorite a chat or group (chat list)"],
        ),
    ]);
    let rows = release_rows(&with, &painter, 100);
    let strip = rows.iter().position(|row| row.contains("NEW KEYS"));
    assert!(strip.is_some(), "{rows:?}");
    assert!(
        rows.iter()
            .any(|row| row.contains(" Ctrl+F ") && row.contains("in chat list")),
        "{rows:?}"
    );
}

#[test]
fn key_rows_align_the_actions_to_the_widest_key() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![section(
        Some("Keys"),
        &["`Ctrl+F` favorite (chat list)", "`Enter` open a group"],
    )]);
    let rows = release_rows(&release, &painter, 100);
    let favorite = rows.iter().find(|row| row.contains("favorite")).unwrap();
    let open = rows
        .iter()
        .find(|row| row.contains("open a group"))
        .unwrap();
    let column_of = |row: &str, word: &str| row.find(word).unwrap();
    assert_eq!(column_of(favorite, "favorite"), column_of(open, "open"));
    assert!(favorite.contains("in chat list"), "{rows:?}");
    assert!(!open.contains("in "), "{rows:?}");
}

#[test]
fn ascii_fallback_uses_brackets_and_ascii_icons() {
    let painter = Painter::new(ColorMode::TrueColor, false);
    let release = release_with(vec![
        section(Some("Highlights"), &["**Fast** start"]),
        section(Some("New"), &["- Star a chat with `Ctrl+F`"]),
        section(Some("Fixes"), &["- Tab title"]),
        section(Some("Keys"), &["`Ctrl+F` favorite (chat list)"]),
    ]);
    let rows = release_rows(&release, &painter, 100);
    assert!(rows.contains(&"* HIGHLIGHTS".to_string()), "{rows:?}");
    assert!(rows.contains(&"+ NEW".to_string()), "{rows:?}");
    assert!(rows.contains(&"v FIXES".to_string()), "{rows:?}");
    assert!(
        rows.iter().any(|row| row.contains("[Ctrl+F] favorite")),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|row| row.starts_with("-- NEW KEYS")),
        "{rows:?}"
    );
    for row in &rows {
        assert!(row.is_ascii(), "{row:?}");
    }
}

#[test]
fn key_cap_at_the_edge_wraps_whole() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let release = release_with(vec![section(
        Some("New"),
        &["- word word word word word word word word `Ctrl+F` opens the list"],
    )]);
    let rows = release_rows(&release, &painter, 50);
    let with_ctrl: Vec<&String> = rows.iter().filter(|row| row.contains("Ctr")).collect();
    assert!(!with_ctrl.is_empty(), "{rows:?}");
    assert!(
        with_ctrl.iter().all(|row| row.contains(" Ctrl+F ")),
        "{rows:?}"
    );
    assert!(rows.iter().all(|row| text_width(row) <= 46), "{rows:?}");
}

fn text_width(row: &str) -> usize {
    crate::text::width(row)
}

#[test]
fn embedded_1_1_2_renders_every_section_and_the_strip() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let rows = release_rows(&embedded_release("1.1.2"), &painter, 100);
    for heading in ["★ HIGHLIGHTS", "✦ NEW", "✔ FIXES", "── NEW KEYS"] {
        assert!(
            rows.iter().any(|row| row.starts_with(heading)),
            "{heading} {rows:?}"
        );
    }
    assert!(
        rows.iter()
            .any(|row| row.contains("in group and folder rows")),
        "{rows:?}"
    );
}
