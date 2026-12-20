use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::TabMarks;
use crate::text::{clip, is_format_char};

const MAX_MARKS_FILE_BYTES: u64 = 4096;
const MAX_MARK_CELLS: usize = 24;

pub fn find_tab_marks_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("tab-marks.toml")
}

pub fn write_tab_marks(launcher_dir: &Path, marks: &TabMarks) -> io::Result<()> {
    let mut table = Table::new();
    for (key, mark) in list_marks(marks) {
        table.insert(key.to_string(), Value::String(mark.to_string()));
    }
    table.insert("progress".to_string(), Value::Boolean(marks.progress));
    let text = toml::to_string(&table).map_err(io::Error::other)?;
    fs::create_dir_all(launcher_dir)?;
    fs::write(find_tab_marks_file(launcher_dir), text)
}

pub fn read_tab_marks(launcher_dir: &Path) -> TabMarks {
    let defaults = TabMarks::default();
    let Some(table) = read_marks_table(&find_tab_marks_file(launcher_dir)) else {
        return defaults;
    };
    TabMarks {
        working: read_mark(&table, "working", defaults.working),
        your_turn: read_mark(&table, "your_turn", defaults.your_turn),
        approval: read_mark(&table, "approval", defaults.approval),
        question: read_mark(&table, "question", defaults.question),
        error: read_mark(&table, "error", defaults.error),
        separator: read_mark(&table, "separator", defaults.separator),
        progress: table
            .get("progress")
            .and_then(Value::as_bool)
            .unwrap_or(defaults.progress),
    }
}

fn list_marks(marks: &TabMarks) -> [(&'static str, &str); 6] {
    [
        ("working", &marks.working),
        ("your_turn", &marks.your_turn),
        ("approval", &marks.approval),
        ("question", &marks.question),
        ("error", &marks.error),
        ("separator", &marks.separator),
    ]
}

fn read_marks_table(path: &Path) -> Option<Table> {
    let size = fs::metadata(path).ok()?.len();
    if size > MAX_MARKS_FILE_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()?.parse::<Table>().ok()
}

fn read_mark(table: &Table, key: &str, fallback: String) -> String {
    let Some(text) = table.get(key).and_then(Value::as_str) else {
        return fallback;
    };
    let printable: String = text
        .chars()
        .filter(|c| !c.is_control() && !is_format_char(*c))
        .collect();
    clip(&printable, MAX_MARK_CELLS)
}
