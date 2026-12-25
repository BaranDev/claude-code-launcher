use std::collections::BTreeMap;
use std::sync::Mutex;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::text;

static CLICKS: Mutex<ClickMap> = Mutex::new(ClickMap::new());

struct ClickMap {
    keys: BTreeMap<String, KeyEvent>,
    rows: Vec<Vec<(usize, String)>>,
}

impl ClickMap {
    const fn new() -> ClickMap {
        ClickMap {
            keys: BTreeMap::new(),
            rows: Vec::new(),
        }
    }

    fn remember_rows(&mut self, rows: &[String], left: usize, top: usize) {
        if self.rows.len() < top + rows.len() {
            self.rows.resize(top + rows.len(), Vec::new());
        }
        for (parts, row) in self.rows[top..].iter_mut().zip(rows) {
            parts.retain(|(start, _)| left > 0 && *start != left);
            parts.push((left, row.clone()));
        }
    }

    fn find_key(&self, col: usize, row: usize) -> Option<KeyEvent> {
        let cells = join_parts(self.rows.get(row)?);
        self.keys
            .iter()
            .filter(|(label, _)| is_label_at(&cells, &lay_out(label), col))
            .max_by_key(|(label, _)| label.len())
            .map(|(_, key)| *key)
    }
}

fn lay_out(words: &str) -> Vec<char> {
    let mut cells = Vec::new();
    for letter in words.chars() {
        cells.push(letter);
        cells.extend(std::iter::repeat_n(
            '\0',
            text::char_width(letter).max(1) - 1,
        ));
    }
    cells
}

fn drop_styles(row: &str) -> String {
    let mut plain = String::with_capacity(row.len());
    let mut letters = row.chars();
    while let Some(letter) = letters.next() {
        if letter != '\x1b' {
            plain.push(letter);
            continue;
        }
        if letters.next() == Some('[') {
            letters.find(|end| ('@'..='~').contains(end));
        }
    }
    plain
}

fn join_parts(parts: &[(usize, String)]) -> Vec<char> {
    let mut cells = Vec::new();
    for (left, row) in parts {
        let part = lay_out(&drop_styles(row));
        if cells.len() < left + part.len() {
            cells.resize(left + part.len(), ' ');
        }
        cells[*left..left + part.len()].copy_from_slice(&part);
    }
    cells
}

fn is_label_at(cells: &[char], label: &[char], col: usize) -> bool {
    let starts = cells.windows(label.len().max(1)).enumerate();
    starts
        .filter(|(start, _)| (*start..start + label.len()).contains(&col))
        .any(|(_, found)| found == label)
}

pub fn parse_key(name: &str) -> Option<KeyEvent> {
    let name = name.to_lowercase();
    if let Some(letter) = name.strip_prefix("ctrl+") {
        let code = match letter {
            "enter" => KeyCode::Enter,
            _ => KeyCode::Char(letter.chars().next()?),
        };
        return Some(KeyEvent::new(code, KeyModifiers::CONTROL));
    }
    let mut letters = name.chars();
    let code = match (name.as_str(), letters.next()?, letters.as_str()) {
        ("enter", ..) => KeyCode::Enter,
        ("esc", ..) => KeyCode::Esc,
        ("tab", ..) => KeyCode::Tab,
        ("space", ..) => KeyCode::Char(' '),
        (_, letter, "") if letter.is_ascii_graphic() => KeyCode::Char(letter),
        (_, 'f', number) => KeyCode::F(number.parse().ok()?),
        _ => return None,
    };
    Some(KeyEvent::new(code, KeyModifiers::NONE))
}

fn change_clicks(change: impl FnOnce(&mut ClickMap)) {
    if let Ok(mut clicks) = CLICKS.lock() {
        change(&mut clicks);
    }
}

pub fn remember_key(label: &str, name: &str) {
    let Some(key) = parse_key(name) else {
        return;
    };
    change_clicks(|clicks| {
        clicks.keys.insert(label.to_string(), key);
    });
}

pub fn remember_rows(rows: &[String], left: usize, top: usize) {
    change_clicks(|clicks| clicks.remember_rows(rows, left, top));
}

pub fn forget_rows() {
    change_clicks(|clicks| clicks.rows.clear());
}

pub fn find_key_at(col: u16, row: u16) -> Option<KeyEvent> {
    let clicks = CLICKS.lock().ok()?;
    clicks.find_key(usize::from(col), usize::from(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_become_keys() {
        for (name, code, modifiers) in [
            ("Enter", KeyCode::Enter, KeyModifiers::NONE),
            ("Ctrl+Enter", KeyCode::Enter, KeyModifiers::CONTROL),
            ("esc", KeyCode::Esc, KeyModifiers::NONE),
            ("Ctrl+E", KeyCode::Char('e'), KeyModifiers::CONTROL),
            ("F1", KeyCode::F(1), KeyModifiers::NONE),
            ("S", KeyCode::Char('s'), KeyModifiers::NONE),
            ("F", KeyCode::Char('f'), KeyModifiers::NONE),
            ("/", KeyCode::Char('/'), KeyModifiers::NONE),
        ] {
            assert_eq!(parse_key(name), Some(KeyEvent::new(code, modifiers)));
        }
        for name in ["", "Up/Down", "↑↓", "type", "@name"] {
            assert_eq!(parse_key(name), None, "{name}");
        }
    }

    #[test]
    fn a_click_finds_the_key_drawn_under_it() {
        let mut clicks = ClickMap::new();
        let mut remember = |label: &str, name: &str| {
            clicks
                .keys
                .insert(label.to_string(), parse_key(name).unwrap());
        };
        remember(" Esc  back", "esc");
        remember(" Enter  open", "enter");
        let footer = "日 \x1b[1;38;2;1;2;3m Enter \x1b[0m open    Esc  back".to_string();
        clicks.remember_rows(&[String::new(), footer], 0, 0);
        let code_at = |clicks: &ClickMap, col, row| clicks.find_key(col, row).map(|key| key.code);
        assert_eq!(code_at(&clicks, 2, 1), None);
        assert_eq!(code_at(&clicks, 3, 1), Some(KeyCode::Enter));
        assert_eq!(code_at(&clicks, 14, 1), Some(KeyCode::Enter));
        assert_eq!(code_at(&clicks, 16, 1), None);
        assert_eq!(code_at(&clicks, 20, 1), Some(KeyCode::Esc));
        assert_eq!(code_at(&clicks, 3, 0), None);
        assert_eq!(code_at(&clicks, 3, 9), None);
        clicks.remember_rows(&["a card over it".to_string()], 2, 1);
        assert_eq!(code_at(&clicks, 5, 1), None);
        assert_eq!(code_at(&clicks, 20, 1), Some(KeyCode::Esc));
        clicks.remember_rows(&["new row".to_string()], 0, 1);
        assert_eq!(code_at(&clicks, 20, 1), None);
    }
}
