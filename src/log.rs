use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const NEW_ISSUE_URL: &str = "https://github.com/BaranDev/claude-code-launcher/issues/new";

pub fn find_log_path(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("logs").join("launcher.log")
}

fn find_rotated_path(log_path: &Path) -> PathBuf {
    log_path.with_file_name("launcher.log.1")
}

pub fn log_event(launcher_dir: &Path, event: &str) {
    if launcher_dir.as_os_str().is_empty() {
        return;
    }
    let _ = append_event(
        launcher_dir,
        event,
        std::env::home_dir().as_deref(),
        SystemTime::now(),
    );
}

pub(crate) fn append_event(
    launcher_dir: &Path,
    event: &str,
    home: Option<&Path>,
    now: SystemTime,
) -> io::Result<()> {
    let path = find_log_path(launcher_dir);
    if let Some(log_dir) = path.parent() {
        fs::create_dir_all(log_dir)?;
    }
    rotate_when_full(&path)?;
    let line = format!("{} {}\n", format_timestamp(now), redact_home(event, home));
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?
        .write_all(line.as_bytes())
}

fn rotate_when_full(log_path: &Path) -> io::Result<()> {
    if !is_log_full(log_path) {
        return Ok(());
    }
    fs::rename(log_path, find_rotated_path(log_path))
}

fn is_log_full(log_path: &Path) -> bool {
    fs::metadata(log_path).is_ok_and(|meta| meta.len() >= 512 * 1024)
}

pub fn read_recent_log(launcher_dir: &Path, max_lines: usize) -> Vec<String> {
    let path = find_log_path(launcher_dir);
    let older = fs::read_to_string(find_rotated_path(&path)).unwrap_or_default();
    let current = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = older
        .lines()
        .chain(current.lines())
        .map(String::from)
        .collect();
    let start = lines.len().saturating_sub(max_lines);
    lines.split_off(start)
}

pub fn display_home_path(path: &Path, home: Option<&Path>) -> String {
    redact_home(&path.display().to_string(), home)
}

pub fn redact_home(text: &str, home: Option<&Path>) -> String {
    let flat: String = text
        .chars()
        .map(|glyph| match glyph {
            '\r' | '\n' => ' ',
            other => other,
        })
        .collect();
    let Some(home) = home else {
        return flat;
    };
    let native = home.display().to_string();
    if native.is_empty() {
        return flat;
    }
    let forward = native.replace('\\', "/");
    flat.replace(&native, "~").replace(&forward, "~")
}

pub fn shorten_id(id: &str) -> String {
    id.chars().take(8).collect()
}

pub fn format_timestamp(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let second_of_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60
    )
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let shifted = days_since_epoch + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

pub fn encode_percent(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

pub fn build_issue_url(
    version: &str,
    os: &str,
    terminal: &str,
    skin: &str,
    log_lines: &[String],
) -> String {
    let environment = format!("{os}, {terminal}, skin {skin}");
    let head = format!(
        "{NEW_ISSUE_URL}?template=bug_report.yml&version={}&environment={}&what={}&steps={}&expected={}&logs=",
        encode_percent(version),
        encode_percent(&environment),
        encode_percent("Replace this with what happened. What did you press and what did you see?"),
        encode_percent("1. Open the launcher\n2. ...\n3. ..."),
        encode_percent("Replace this with what you expected instead.")
    );
    let budget = 7000_usize.saturating_sub(head.len());
    format!("{head}{}", select_log_tail(log_lines, budget))
}

fn select_log_tail(log_lines: &[String], budget: usize) -> String {
    let mut used = 0;
    let mut kept: Vec<String> = Vec::new();
    for line in log_lines.iter().rev() {
        let encoded = encode_percent(line);
        let separator = if kept.is_empty() { 0 } else { 3 };
        let cost = encoded.len() + separator;
        if used + cost > budget {
            break;
        }
        used += cost;
        kept.push(encoded);
    }
    kept.reverse();
    kept.join("%0A")
}
