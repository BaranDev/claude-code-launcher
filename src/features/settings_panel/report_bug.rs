use std::path::Path;

use crate::log::{build_issue_url, display_home_path, find_log_path, read_recent_log};
use crate::open_url::open_url;

pub fn start_bug_report(launcher_dir: &Path, terminal: &str, skin: &str) -> String {
    let log_lines = read_recent_log(launcher_dir, 200);
    let url = build_issue_url(
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        terminal,
        skin,
        &log_lines,
    );
    open_url(&url);
    bug_report_message(&display_home_path(
        &find_log_path(launcher_dir),
        std::env::home_dir().as_deref(),
    ))
}

pub fn bug_report_message(shown_log_path: &str) -> String {
    format!(
        "Opened a bug report in your browser. Review the log before you submit. The full log is in {shown_log_path}"
    )
}
