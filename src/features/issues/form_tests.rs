use std::fs;

use crate::features::issues::form::{
    IssueChoice, bug_report_message, build_feature_url, build_issue_opening,
};
use crate::log::encode_percent;

const BUG_FORM: &str = include_str!("../../../.github/ISSUE_TEMPLATE/bug_report.yml");
const FEATURE_FORM: &str = include_str!("../../../.github/ISSUE_TEMPLATE/feature_request.yml");

fn form_field_ids(form: &str) -> Vec<&str> {
    form.lines()
        .filter_map(|line| line.trim().strip_prefix("id: "))
        .collect()
}

fn bug_url_in(launcher: &std::path::Path) -> String {
    build_issue_opening(
        IssueChoice::ReportBug,
        launcher,
        "Windows Terminal",
        "Night Sky",
    )
    .url
}

fn write_launcher_log(launcher: &std::path::Path, lines: &[String]) {
    let logs = launcher.join("logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join("launcher.log"), lines.join("\n") + "\n").unwrap();
}

#[test]
fn the_bug_choice_opens_the_bug_form() {
    let root = tempfile::tempdir().unwrap();
    let url = bug_url_in(&root.path().join("launcher"));
    assert!(
        url.starts_with(
            "https://github.com/BaranDev/claude-code-launcher/issues/new?template=bug_report.yml&"
        ),
        "{url}"
    );
}

#[test]
fn the_feature_choice_opens_the_feature_form() {
    let opening = build_issue_opening(
        IssueChoice::RequestFeature,
        std::path::Path::new("unused"),
        "wt",
        "Night Sky",
    );
    assert!(
        opening
            .url
            .starts_with("https://github.com/BaranDev/claude-code-launcher/issues/new?template=feature_request.yml&"),
        "{}",
        opening.url
    );
}

#[test]
fn every_bug_form_field_is_in_the_url_with_placeholder_text() {
    let root = tempfile::tempdir().unwrap();
    let url = bug_url_in(&root.path().join("launcher"));
    let ids = form_field_ids(BUG_FORM);
    assert_eq!(
        ids,
        [
            "what",
            "steps",
            "expected",
            "version",
            "environment",
            "logs"
        ]
    );
    for id in ids {
        assert!(url.contains(&format!("&{id}=")), "missing {id}");
    }
    let placeholders = [
        (
            "what",
            "Replace this with what happened. What did you press and what did you see?",
        ),
        ("steps", "1. Open the launcher\n2. ...\n3. ..."),
        ("expected", "Replace this with what you expected instead."),
    ];
    for (id, text) in placeholders {
        assert!(
            url.contains(&format!("&{id}={}", encode_percent(text))),
            "{id}"
        );
    }
}

#[test]
fn every_feature_form_field_is_in_the_url_with_placeholder_text() {
    let url = build_feature_url("1.1.3");
    let ids = form_field_ids(FEATURE_FORM);
    assert_eq!(ids, ["idea", "problem", "example", "version"]);
    for id in ids {
        assert!(url.contains(&format!("&{id}=")), "missing {id}");
    }
    assert!(url.contains(&format!("&version={}", encode_percent("1.1.3"))));
    assert!(url.contains(&format!(
        "&idea={}",
        encode_percent("Replace this with your idea in a few words.")
    )));
}

#[test]
fn the_bug_url_stays_within_the_limit_with_a_huge_log() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let lines: Vec<String> = (0..40_000)
        .map(|index| format!("2026-12-21T14:03:24Z line {index:06} padding padding padding"))
        .collect();
    write_launcher_log(&launcher, &lines);
    let url = bug_url_in(&launcher);
    assert!(url.len() <= 7000, "{}", url.len());
    assert!(url.contains(&encode_percent("line 039999")));
    assert!(!url.contains(&encode_percent("line 000000")));
}

#[test]
fn the_feature_url_stays_within_the_limit() {
    assert!(build_feature_url(&"9".repeat(500)).len() <= 7000);
}

#[test]
fn the_feature_form_has_its_ids_title_and_label() {
    for id in ["id: idea", "id: problem", "id: example", "id: version"] {
        assert!(FEATURE_FORM.contains(id), "missing {id}");
    }
    assert!(FEATURE_FORM.contains("title: \"[idea] \""));
    assert!(FEATURE_FORM.contains("labels: [\"enhancement\"]"));
}

#[test]
fn placeholder_text_in_the_urls_is_plain_prose() {
    let root = tempfile::tempdir().unwrap();
    let bug = bug_url_in(&root.path().join("launcher"));
    let bug_fields = &bug[bug.find("&what=").unwrap()..bug.find("&logs=").unwrap()];
    let feature = build_feature_url("1.1.3");
    let feature_fields = &feature[feature.find("&idea=").unwrap()..];
    for fields in [bug_fields, feature_fields] {
        for banned in ["%3A", "%3B", "%E2%80%94", "%E2%80%93"] {
            assert!(!fields.contains(banned), "{banned} in {fields}");
        }
    }
}

#[test]
fn the_messages_are_plain_prose() {
    let messages = [
        bug_report_message("~/.claude/launcher/logs/launcher.log"),
        build_issue_opening(
            IssueChoice::RequestFeature,
            std::path::Path::new("unused"),
            "wt",
            "Night Sky",
        )
        .message,
    ];
    for message in messages {
        assert!(!message.contains(':'), "{message}");
        assert!(!message.contains(';'), "{message}");
        assert!(!message.contains('\u{2014}'), "{message}");
    }
}

#[test]
fn a_bug_report_opens_the_log_file_when_it_exists() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let log_path = crate::log::find_log_path(&launcher);
    fs::create_dir_all(log_path.parent().unwrap()).unwrap();
    fs::write(&log_path, "2026-12-21T10:00:00Z start\n").unwrap();
    let opening = build_issue_opening(IssueChoice::ReportBug, &launcher, "wt", "voyage");
    assert_eq!(opening.log_file, Some(log_path));
}

#[test]
fn no_log_file_opens_without_a_log_or_for_a_feature_request() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let bug = build_issue_opening(IssueChoice::ReportBug, &launcher, "wt", "voyage");
    let feature = build_issue_opening(IssueChoice::RequestFeature, &launcher, "wt", "voyage");
    assert_eq!(bug.log_file, None);
    assert_eq!(feature.log_file, None);
}
