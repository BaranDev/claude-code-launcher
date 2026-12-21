use super::changelog::*;
use super::changelog_markup::*;

fn section_titles(release: &Release) -> Vec<Option<&str>> {
    release
        .sections
        .iter()
        .map(|section| section.title.as_deref())
        .collect()
}

#[test]
fn parses_the_embedded_1_1_2_sections() {
    let releases = parse_changelog(EMBEDDED_CHANGELOG);
    let release = releases
        .iter()
        .find(|release| release.version == "1.1.2")
        .expect("1.1.2 section");
    assert_eq!(
        section_titles(release),
        [Some("Highlights"), Some("New"), Some("Fixes"), Some("Keys")]
    );
    let keys = &release.sections[3].items;
    assert_eq!(keys.len(), 8);
    let first = parse_key_item(strip_bullet(&keys[0]));
    assert_eq!(first.key, "Ctrl+F");
    assert_eq!(first.action, "favorite a chat or group");
    assert_eq!(first.location.as_deref(), Some("chat list"));
    let last = parse_key_item(strip_bullet(&keys[6]));
    assert_eq!(last.key, "Enter");
    assert_eq!(last.location.as_deref(), Some("group and folder rows"));
    let actions = parse_key_item(strip_bullet(&keys[7]));
    assert_eq!(actions.key, "Ctrl+K");
    assert_eq!(actions.location.as_deref(), Some("every screen"));
}

#[test]
fn key_item_without_a_location_keeps_the_whole_action() {
    let item = parse_key_item("`Esc` close the page");
    assert_eq!(item.key, "Esc");
    assert_eq!(item.action, "close the page");
    assert_eq!(item.location, None);
}

#[test]
fn key_item_without_a_key_keeps_the_text() {
    let item = parse_key_item("just some text (where)");
    assert_eq!(item.key, "");
    assert_eq!(item.action, "just some text (where)");
    assert_eq!(item.location, None);
}

#[test]
fn old_releases_have_one_untitled_section() {
    let releases = parse_changelog("## 1.0.2\n- b\n- `ccl update` checks\n");
    assert_eq!(section_titles(&releases[0]), [None]);
    assert_eq!(
        releases[0].sections[0].items,
        ["- b", "- `ccl update` checks"]
    );
}

#[test]
fn lines_after_a_section_heading_belong_to_it() {
    let releases =
        parse_changelog("## 2.0.0\nLead\n### New\n- one\n### Keys\n- `F1` help (page)\n");
    assert_eq!(
        section_titles(&releases[0]),
        [None, Some("New"), Some("Keys")]
    );
    assert_eq!(releases[0].sections[0].items, ["Lead"]);
    assert_eq!(releases[0].sections[1].items, ["- one"]);
}

#[test]
fn span_parser_reads_keys_and_strong_text() {
    assert_eq!(
        parse_spans("Use `Ctrl+F` and **bold** end"),
        [
            Span::Plain("Use ".to_string()),
            Span::Key("Ctrl+F".to_string()),
            Span::Plain(" and ".to_string()),
            Span::Strong("bold".to_string()),
            Span::Plain(" end".to_string()),
        ]
    );
}

#[test]
fn span_parser_keeps_unmatched_marks_as_text() {
    assert_eq!(parse_spans("a ` b"), [Span::Plain("a ` b".to_string())]);
    assert_eq!(
        parse_spans("**open and `closed` too"),
        [
            Span::Plain("**open and ".to_string()),
            Span::Key("closed".to_string()),
            Span::Plain(" too".to_string()),
        ]
    );
    assert_eq!(parse_spans("``"), [Span::Plain("``".to_string())]);
}
