use std::path::{Path, PathBuf};

use crate::log::{
    NEW_ISSUE_URL, build_issue_url, display_home_path, encode_percent, find_log_path,
    read_recent_log,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueChoice {
    ReportBug,
    RequestFeature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueOpening {
    pub url: String,
    pub message: String,
    pub log_file: Option<PathBuf>,
}

pub fn build_issue_opening(
    choice: IssueChoice,
    launcher_dir: &Path,
    terminal: &str,
    skin: &str,
) -> IssueOpening {
    match choice {
        IssueChoice::ReportBug => build_bug_opening(launcher_dir, terminal, skin),
        IssueChoice::RequestFeature => IssueOpening {
            url: build_feature_url(VERSION),
            message: "Opened a feature request in your browser. Fill in the form and submit it on GitHub.".to_string(),
            log_file: None,
        },
    }
}

fn build_bug_opening(launcher_dir: &Path, terminal: &str, skin: &str) -> IssueOpening {
    let log_lines = read_recent_log(launcher_dir, 200);
    let url = build_issue_url(VERSION, std::env::consts::OS, terminal, skin, &log_lines);
    let log_path = find_log_path(launcher_dir);
    let shown_log = display_home_path(&log_path, std::env::home_dir().as_deref());
    IssueOpening {
        url,
        message: bug_report_message(&shown_log),
        log_file: log_path.is_file().then_some(log_path),
    }
}

pub fn bug_report_message(shown_log_path: &str) -> String {
    format!(
        "Opened a bug report in your browser and the log in your text editor. Review the log before you submit. The full log is in {shown_log_path}"
    )
}

pub fn build_feature_url(version: &str) -> String {
    format!(
        "{NEW_ISSUE_URL}?template=feature_request.yml&idea={}&problem={}&example={}&version={}",
        encode_percent("Replace this with your idea in a few words."),
        encode_percent("Replace this with what it would make easier for you."),
        encode_percent("Replace this with how you picture it looking or working."),
        encode_percent(version),
    )
}
