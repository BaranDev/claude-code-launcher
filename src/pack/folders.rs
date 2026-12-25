use std::io::{self, BufRead, Write};

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_string()
}

fn is_windows_path(path: &str) -> bool {
    path.as_bytes().get(1) == Some(&b':') || path.starts_with("\\\\") || path.starts_with("//")
}

pub fn is_network_path(path: &str) -> bool {
    normalize_path(path).starts_with("//")
}

fn match_prefix<'a>(path: &'a str, old: &str, ignores_case: bool) -> Option<&'a str> {
    let head = path.get(..old.len())?;
    let is_same = match ignores_case {
        true => head.to_lowercase() == old.to_lowercase(),
        false => head == old,
    };
    let rest = &path[old.len()..];
    (is_same && (rest.is_empty() || rest.starts_with('/'))).then_some(rest)
}

fn sort_longest_first(map: &[(String, String)]) -> Vec<&(String, String)> {
    let mut pairs: Vec<&(String, String)> = map.iter().filter(|pair| !pair.0.is_empty()).collect();
    pairs.sort_by_key(|pair| std::cmp::Reverse(normalize_path(&pair.0).len()));
    pairs
}

fn join_folder(new: &str, rest: &str) -> String {
    let trimmed = new.trim_end_matches(['\\', '/']);
    let uses_backslash = new.contains('\\') || (is_windows_path(new) && !new.contains('/'));
    let joined = match uses_backslash {
        true => format!("{trimmed}{}", rest.replace('/', "\\")),
        false => format!("{trimmed}{rest}"),
    };
    match joined.is_empty() {
        true => new.to_string(),
        false => joined,
    }
}

pub(super) fn translate_path(path: &str, map: &[(String, String)]) -> Option<String> {
    let plain = normalize_path(path);
    sort_longest_first(map).into_iter().find_map(|(old, new)| {
        let rest = match_prefix(&plain, &normalize_path(old), is_windows_path(old))?;
        Some(join_folder(new, rest))
    })
}

pub(super) fn encode_folder(path: &str) -> String {
    path.chars()
        .map(|letter| match letter.is_ascii_alphanumeric() {
            true => letter.to_string(),
            false => "-".repeat(letter.len_utf16()),
        })
        .collect()
}

fn translate_by_prefix(name: &str, map: &[(String, String)]) -> Option<String> {
    sort_longest_first(map).into_iter().find_map(|(old, new)| {
        let encoded = encode_folder(old.trim_end_matches(['\\', '/']));
        let head = name.get(..encoded.len())?;
        let is_same = match is_windows_path(old) {
            true => head.eq_ignore_ascii_case(&encoded),
            false => head == encoded,
        };
        let rest = &name[encoded.len()..];
        (is_same && (rest.is_empty() || rest.starts_with('-'))).then_some(())?;
        let new = new.trim_end_matches(['\\', '/']);
        Some(format!("{}{rest}", encode_folder(new)))
    })
}

pub(super) fn translate_folder_name(
    name: &str,
    known_folders: &[String],
    map: &[(String, String)],
) -> String {
    let known = known_folders
        .iter()
        .find(|folder| encode_folder(folder).eq_ignore_ascii_case(name));
    let translated = match known {
        Some(folder) => translate_path(folder, map).map(|new| encode_folder(&new)),
        None => translate_by_prefix(name, map),
    };
    translated.unwrap_or_else(|| name.to_string())
}

fn find_string_end(body: &str) -> Option<usize> {
    let mut is_escaped = false;
    for (index, byte) in body.bytes().enumerate() {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = true,
            b'"' => return Some(index),
            _ => {}
        }
    }
    None
}

fn translate_quoted(body: &str, map: &[(String, String)]) -> Option<String> {
    let path: String = serde_json::from_str(&format!("\"{body}\"")).ok()?;
    let quoted = serde_json::to_string(&translate_path(&path, map)?).ok()?;
    Some(quoted[1..quoted.len() - 1].to_string())
}

pub(super) fn translate_line(line: &str, key: &str, map: &[(String, String)]) -> String {
    let marker = format!("\"{key}\":\"");
    let mut done = String::new();
    let mut rest = line;
    while let Some(start) = rest.find(&marker) {
        let (head, tail) = rest.split_at(start + marker.len());
        done.push_str(head);
        let length = find_string_end(tail).unwrap_or(0);
        let body = &tail[..length];
        done.push_str(&translate_quoted(body, map).unwrap_or_else(|| body.to_string()));
        rest = &tail[length..];
    }
    done.push_str(rest);
    done
}

pub(super) fn copy_translated(
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    key: &str,
    map: &[(String, String)],
) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        match std::str::from_utf8(&line) {
            Ok(text) => out.write_all(translate_line(text, key, map).as_bytes())?,
            Err(_) => out.write_all(&line)?,
        }
    }
}
