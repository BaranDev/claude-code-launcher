use crate::features::whats_new::{WhatsNewNeed, build_whats_new_page, render_whats_new};
use crate::setup::update::parse_version;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::updates::changelog::{EMBEDDED_CHANGELOG, parse_changelog};

fn listed_versions(releases: &[crate::updates::changelog::Release]) -> Vec<String> {
    releases
        .iter()
        .map(|release| release.version.clone())
        .collect()
}

fn changelog_versions_up_to(current: &str) -> Vec<String> {
    let ceiling = parse_version(current).expect("current version parses");
    let mut versions: Vec<(String, [u64; 3])> = parse_changelog(EMBEDDED_CHANGELOG)
        .into_iter()
        .filter_map(|release| {
            let version = parse_version(&release.version)?;
            (version <= ceiling).then_some((release.version, version))
        })
        .collect();
    versions.sort_by_key(|(_, version)| std::cmp::Reverse(*version));
    versions.into_iter().map(|(name, _)| name).collect()
}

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

#[test]
fn ctrl_o_page_lists_every_version_up_to_current_newest_first() {
    let current = env!("CARGO_PKG_VERSION");
    let expected = changelog_versions_up_to(current);
    let page = build_whats_new_page(&WhatsNewNeed::Everything, current, false);
    assert!(expected.len() > 1, "embedded changelog has older releases");
    assert_eq!(listed_versions(&page.releases), expected);
    assert_eq!(
        page.title,
        format!("What's new in claude-launcher {current}")
    );
}

#[test]
fn ctrl_o_page_renders_every_version_heading_in_order() {
    let current = env!("CARGO_PKG_VERSION");
    let expected = changelog_versions_up_to(current);
    let page = build_whats_new_page(&WhatsNewNeed::Everything, current, false);
    let painter = Painter::new(ColorMode::Palette16, false);
    let colors = builtin_skin().colors;
    let text = render_whats_new(&page, 0, (100, 4000), &colors, &painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    let mut from = 0;
    for version in &expected {
        let found = text[from..]
            .find(version.as_str())
            .unwrap_or_else(|| panic!("heading {version} is missing or out of order"));
        from += found + version.len();
    }
}

#[test]
fn after_update_page_lists_only_versions_since_last_run() {
    let page = build_whats_new_page(&WhatsNewNeed::Since("1.1.1".to_string()), "1.1.3", false);
    assert_eq!(listed_versions(&page.releases), ["1.1.3", "1.1.2"]);
}

#[test]
fn only_current_page_still_lists_just_the_current_version() {
    let page = build_whats_new_page(&WhatsNewNeed::OnlyCurrent, "1.1.3", false);
    assert_eq!(listed_versions(&page.releases), ["1.1.3"]);
}
