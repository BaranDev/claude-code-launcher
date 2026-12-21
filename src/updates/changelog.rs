use std::process::Command;

use crate::setup::update::{parse_version, run_and_capture};

pub const EMBEDDED_CHANGELOG: &str = include_str!("../../CHANGELOG.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: Option<String>,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub sections: Vec<Section>,
}

fn read_heading_version(line: &str) -> Option<Option<String>> {
    let rest = line.strip_prefix("## ")?.trim();
    let version = rest.strip_prefix('v').unwrap_or(rest);
    Some(parse_version(version).map(|_| version.to_string()))
}

fn read_section_title(line: &str) -> Option<&str> {
    line.strip_prefix("### ")
        .map(str::trim)
        .filter(|title| !title.is_empty())
}

fn push_item(release: &mut Release, line: &str) {
    if release.sections.is_empty() {
        release.sections.push(Section {
            title: None,
            items: Vec::new(),
        });
    }
    if let Some(section) = release.sections.last_mut() {
        section.items.push(line.to_string());
    }
}

fn add_body_line(release: &mut Release, line: &str) {
    match read_section_title(line) {
        Some(title) => release.sections.push(Section {
            title: Some(title.to_string()),
            items: Vec::new(),
        }),
        None => push_item(release, line),
    }
}

pub fn parse_changelog(text: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    let mut is_inside_release = false;
    for line in text.lines() {
        let heading = read_heading_version(line);
        is_inside_release = heading.as_ref().map_or(is_inside_release, Option::is_some);
        let trimmed = line.trim_end();
        match (heading, releases.last_mut()) {
            (Some(Some(version)), _) => releases.push(Release {
                version,
                sections: Vec::new(),
            }),
            (None, Some(release)) if is_inside_release && !trimmed.is_empty() => {
                add_body_line(release, trimmed)
            }
            _ => {}
        }
    }
    releases
}

fn is_wanted_version(version: [u64; 3], after: Option<[u64; 3]>, up_to: [u64; 3]) -> bool {
    match after {
        Some(after) => after < version && version <= up_to,
        None => version == up_to,
    }
}

fn pick_matching(releases: &[Release], keeps: impl Fn([u64; 3]) -> bool) -> Vec<Release> {
    let mut picked: Vec<(Release, [u64; 3])> = releases
        .iter()
        .filter_map(|release| Some((release.clone(), parse_version(&release.version)?)))
        .filter(|(_, version)| keeps(*version))
        .collect();
    picked.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    picked.into_iter().map(|(release, _)| release).collect()
}

pub fn pick_releases(releases: &[Release], after: Option<&str>, up_to: &str) -> Vec<Release> {
    let Some(up_to) = parse_version(up_to) else {
        return Vec::new();
    };
    let after = after.map(parse_version);
    if after == Some(None) {
        return Vec::new();
    }
    pick_matching(releases, |version| {
        is_wanted_version(version, after.flatten(), up_to)
    })
}

pub fn pick_every_release(releases: &[Release], up_to: &str) -> Vec<Release> {
    let Some(up_to) = parse_version(up_to) else {
        return Vec::new();
    };
    pick_matching(releases, |version| version <= up_to)
}

pub fn fetch_changelog(version: &str) -> Result<String, String> {
    run_and_capture(Command::new("curl").args([
        "-fsSL",
        "--max-time",
        "10",
        &format!(
            "https://raw.githubusercontent.com/BaranDev/claude-code-launcher/v{version}/CHANGELOG.md"
        ),
    ]))
}
