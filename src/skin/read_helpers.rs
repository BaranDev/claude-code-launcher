use serde::de::DeserializeOwned;
use toml::{Table, Value};

use super::{SkinIssue, sections};

pub(super) fn issue(path: &str, message: String) -> SkinIssue {
    SkinIssue {
        path: path.to_string(),
        message,
    }
}

pub(super) fn join_path(parent: &str, key: &str) -> String {
    match parent.is_empty() {
        true => key.to_string(),
        false => format!("{parent}.{key}"),
    }
}

fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_char) in right.iter().enumerate() {
            let substitution = previous[column] + usize::from(left_char != *right_char);
            let cheapest = substitution
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
            current.push(cheapest);
        }
        previous = current;
    }
    previous[right.len()]
}

pub(super) fn closest_key<'a>(key: &str, known: &[&'a str]) -> Option<&'a str> {
    known
        .iter()
        .map(|candidate| (edit_distance(key, candidate), *candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

fn unknown_key_issue(parent: &str, key: &str, known: &[&str]) -> SkinIssue {
    let hint = match closest_key(key, known) {
        Some(candidate) => format!(", did you mean `{candidate}`?"),
        None => String::new(),
    };
    issue(
        &join_path(parent, key),
        format!("unknown key `{key}`{hint}"),
    )
}

pub(super) fn report_unknown_keys(
    table: &Table,
    parent: &str,
    known: &[&str],
    issues: &mut Vec<SkinIssue>,
) {
    for key in table.keys().filter(|key| !known.contains(&key.as_str())) {
        issues.push(unknown_key_issue(parent, key, known));
    }
}

fn read_text(table: &Table, key: &str, fallback: &str, issues: &mut Vec<SkinIssue>) -> String {
    match table.get(key) {
        None => fallback.to_string(),
        Some(Value::String(text)) => text.clone(),
        Some(_) => {
            issues.push(issue(key, "expected text in quotes".to_string()));
            fallback.to_string()
        }
    }
}

pub(super) fn read_clean_text(
    table: &Table,
    key: &str,
    fallback: &str,
    issues: &mut Vec<SkinIssue>,
) -> String {
    let mut text = read_text(table, key, fallback, issues);
    sections::strip_controls(&mut text, false, key, issues);
    text
}

pub(super) fn read_section<T: DeserializeOwned + Default>(
    table: &Table,
    key: &str,
    known: &[&str],
    issues: &mut Vec<SkinIssue>,
) -> T {
    let Some(value) = table.get(key) else {
        return T::default();
    };
    let Some(section) = value.as_table() else {
        issues.push(issue(key, format!("expected a [{key}] section")));
        return T::default();
    };
    report_unknown_keys(section, key, known, issues);
    decode_table(section, key, &[], issues).unwrap_or_default()
}

pub(super) fn decode_table<T: DeserializeOwned>(
    table: &Table,
    path: &str,
    always_keep: &[&str],
    issues: &mut Vec<SkinIssue>,
) -> Option<T> {
    let mut kept = Table::new();
    for (key, value) in table {
        let mut probe = Table::new();
        for name in always_keep {
            if let Some(fixed) = table.get(*name) {
                probe.insert((*name).to_string(), fixed.clone());
            }
        }
        probe.insert(key.clone(), value.clone());
        match Value::Table(probe).try_into::<T>() {
            Ok(_) => {
                kept.insert(key.clone(), value.clone());
            }
            Err(error) => issues.push(issue(&join_path(path, key), error.message().to_string())),
        }
    }
    match Value::Table(kept).try_into::<T>() {
        Ok(decoded) => Some(decoded),
        Err(error) => {
            issues.push(issue(path, error.message().to_string()));
            None
        }
    }
}
