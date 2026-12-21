use super::changelog::*;

#[test]
fn parses_sections_newest_first() {
    let text = "# Changelog\n\n## 1.0.2\n- b\n\n## Notes\n- ignored\n\n## v1.0.1\n- a\n";
    let releases = parse_changelog(text);
    assert_eq!(
        releases
            .iter()
            .map(|r| r.version.as_str())
            .collect::<Vec<_>>(),
        ["1.0.2", "1.0.1"]
    );
    assert_eq!(releases[0].sections[0].items, ["- b"]);
    assert_eq!(releases[1].sections[0].items, ["- a"]);
}

#[test]
fn picks_the_range_after_up_to() {
    let releases = parse_changelog("## 1.0.4\n- d\n## 1.0.3\n- c\n## 1.0.1\n- a\n");
    let picked = pick_releases(&releases, Some("1.0.1"), "1.0.4");
    assert_eq!(
        picked
            .iter()
            .map(|r| r.version.as_str())
            .collect::<Vec<_>>(),
        ["1.0.4", "1.0.3"]
    );
    assert!(pick_releases(&releases, Some("1.0.4"), "1.0.4").is_empty());
    assert_eq!(pick_releases(&releases, None, "1.0.3")[0].version, "1.0.3");
}

#[test]
fn bad_text_gives_no_releases() {
    assert!(parse_changelog("").is_empty());
    assert!(parse_changelog("## soon\n- x\n").is_empty());
}

#[test]
fn embedded_changelog_has_the_crate_version() {
    let releases = parse_changelog(EMBEDDED_CHANGELOG);
    assert_eq!(releases[0].version, env!("CARGO_PKG_VERSION"));
}
