use serde_json::{Map, Value};

const DELIMITERS: &str = " \t\r\n\"'`=&?;,()<>|{}[]";

const KEY_PREFIXES: [&str; 12] = [
    "sk-",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "AKIA",
    "AIza",
    "glpat-",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Strictness {
    AnyRandomText,
    KnownKeysOnly,
}

fn is_secret_name(name: &str) -> bool {
    let plain: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    if plain.ends_with("helper") {
        return false;
    }
    ["apikey", "token", "password", "secret", "authorization"]
        .iter()
        .any(|word| plain.contains(word))
}

fn is_secret_flag(text: &str) -> bool {
    text.starts_with('-') && !text.contains([' ', '=']) && is_secret_name(text)
}

fn is_variable_reference(text: &str) -> bool {
    let is_dollar = text.starts_with('$') && !text.contains(' ');
    let is_percent = text.len() > 2 && text.starts_with('%') && text.ends_with('%');
    is_dollar || is_percent
}

fn has_known_prefix(word: &str) -> bool {
    KEY_PREFIXES
        .iter()
        .any(|prefix| word.starts_with(prefix) && word.len() >= prefix.len() + 10)
}

fn is_random_text(word: &str) -> bool {
    let is_key_alphabet = word
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"_-+.".contains(&byte));
    let has_long_run = word
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .any(|run| run.len() >= 16);
    word.len() >= 32
        && is_key_alphabet
        && has_long_run
        && word.bytes().any(|byte| byte.is_ascii_digit())
        && word.bytes().any(|byte| byte.is_ascii_alphabetic())
}

fn looks_like_key(word: &str, strictness: Strictness) -> bool {
    word.split(['/', '\\', ':', '@']).any(|part| {
        has_known_prefix(part) || (strictness == Strictness::AnyRandomText && is_random_text(part))
    })
}

fn remove_url_login(word: &str) -> Option<String> {
    let start = word.find("://")? + 3;
    let rest = &word[start..];
    let host_end = rest.find('/').unwrap_or(rest.len());
    let at = rest[..host_end].rfind('@')?;
    rest[..at].contains(':').then_some(())?;
    Some(format!("{}{}", &word[..start], &rest[at + 1..]))
}

#[derive(Default)]
struct WordState {
    is_value_next: bool,
    is_header_open: bool,
    last_name: String,
}

fn is_scheme(word: &str) -> bool {
    ["bearer", "basic", "token"]
        .iter()
        .any(|scheme| word.eq_ignore_ascii_case(scheme))
}

fn split_secret_header(word: &str) -> Option<(&str, &str)> {
    word.split_once(':')
        .filter(|(name, _)| is_secret_name(name))
}

fn is_header_key(value: &str) -> bool {
    let has_digit = value.bytes().any(|byte| byte.is_ascii_digit());
    (value.len() >= 6 && has_digit) || value.len() >= 16
}

fn clean_word(word: &str, state: &mut WordState, strictness: Strictness) -> String {
    let is_header_value =
        state.is_header_open && word.starts_with(|first: char| first.is_ascii_alphanumeric());
    let must_blank = (state.is_value_next || is_header_value)
        && !word.starts_with('-')
        && !is_variable_reference(word);
    let (name, value) = split_secret_header(word).unwrap_or_default();
    state.is_header_open = !name.is_empty() && value.is_empty();
    state.is_value_next = is_secret_flag(word)
        || word.eq_ignore_ascii_case("bearer")
        || is_scheme(value)
        || (must_blank && is_scheme(word));
    state.last_name = word.to_string();
    if must_blank && !is_scheme(word) {
        return String::new();
    }
    if is_header_key(value) && !is_variable_reference(value) {
        return format!("{name}:");
    }
    if let Some(cleaned) = remove_url_login(word) {
        return cleaned;
    }
    match looks_like_key(word, strictness) {
        true => String::new(),
        false => word.to_string(),
    }
}

pub(super) fn scrub_text(text: &str, strictness: Strictness) -> String {
    let mut state = WordState::default();
    let mut cleaned = String::new();
    for piece in text.split_inclusive(|letter| DELIMITERS.contains(letter)) {
        let word = piece.trim_end_matches(|letter| DELIMITERS.contains(letter));
        let delimiter = &piece[word.len()..];
        if !word.is_empty() {
            cleaned.push_str(&clean_word(word, &mut state, strictness));
        }
        cleaned.push_str(delimiter);
        let is_assignment = delimiter == "=" && is_secret_name(&state.last_name);
        state.is_value_next |= is_assignment;
    }
    cleaned
}

struct Scrubber<'a> {
    label: &'a str,
    strictness: Strictness,
    blanked: &'a mut Vec<String>,
}

fn join_trail(trail: &str, key: &str) -> String {
    match trail.is_empty() {
        true => key.to_string(),
        false => format!("{trail}.{key}"),
    }
}

impl Scrubber<'_> {
    fn note(&mut self, trail: &str) {
        let place = format!("{}, {trail}", self.label);
        if !self.blanked.contains(&place) {
            self.blanked.push(place);
        }
    }

    fn walk(&mut self, value: &mut Value, trail: &str, is_secret: bool) {
        match value {
            Value::String(text) => self.clean_string(text, trail, is_secret),
            Value::Object(map) => self.walk_object(map, trail, is_secret),
            Value::Array(items) => self.walk_array(items, trail, is_secret),
            _ => {}
        }
    }

    fn walk_object(&mut self, map: &mut Map<String, Value>, trail: &str, is_secret: bool) {
        for (key, item) in map {
            let hides_children = key == "env" || key == "headers" || is_secret_name(key);
            let inner = match key.as_str() {
                "env" | "headers" if self.label.starts_with("MCP server") => trail.to_string(),
                _ => join_trail(trail, key),
            };
            self.walk(item, &inner, is_secret || hides_children);
        }
    }

    fn walk_array(&mut self, items: &mut [Value], trail: &str, is_secret: bool) {
        let mut follows_flag = false;
        for (index, item) in items.iter_mut().enumerate() {
            let is_flag = item.as_str().is_some_and(is_secret_flag);
            let inner = format!("{trail} {}", index + 1);
            self.walk(item, &inner, is_secret || (follows_flag && !is_flag));
            follows_flag = is_flag;
        }
    }

    fn clean_string(&mut self, text: &mut String, trail: &str, is_secret: bool) {
        if text.is_empty() || is_variable_reference(text) {
            return;
        }
        let cleaned = match is_secret {
            true => String::new(),
            false => scrub_text(text, self.strictness),
        };
        if cleaned == *text {
            return;
        }
        *text = cleaned;
        self.note(trail);
    }
}

pub(super) fn blank_keys(
    value: &mut Value,
    label: &str,
    strictness: Strictness,
    blanked: &mut Vec<String>,
) {
    let mut scrubber = Scrubber {
        label,
        strictness,
        blanked,
    };
    scrubber.walk(value, "", false);
}
