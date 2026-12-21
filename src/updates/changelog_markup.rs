#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Plain(String),
    Key(String),
    Strong(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyItem {
    pub key: String,
    pub action: String,
    pub location: Option<String>,
}

pub fn strip_bullet(item: &str) -> &str {
    item.strip_prefix("- ").unwrap_or(item)
}

fn read_delimited<'a>(rest: &'a str, mark: &str) -> Option<(String, &'a str)> {
    let body = rest.strip_prefix(mark)?;
    let (inner, after) = body.split_once(mark)?;
    match inner.is_empty() {
        true => None,
        false => Some((inner.to_string(), after)),
    }
}

fn read_mark(rest: &str) -> Option<(Span, &str)> {
    if let Some((inner, after)) = read_delimited(rest, "`") {
        return Some((Span::Key(inner), after));
    }
    read_delimited(rest, "**").map(|(inner, after)| (Span::Strong(inner), after))
}

fn flush_plain(plain: &mut String, spans: &mut Vec<Span>) {
    if plain.is_empty() {
        return;
    }
    spans.push(Span::Plain(std::mem::take(plain)));
}

pub fn parse_spans(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(glyph) = rest.chars().next() {
        match read_mark(rest) {
            Some((span, after)) => {
                flush_plain(&mut plain, &mut spans);
                spans.push(span);
                rest = after;
            }
            None => {
                plain.push(glyph);
                rest = &rest[glyph.len_utf8()..];
            }
        }
    }
    flush_plain(&mut plain, &mut spans);
    spans
}

pub fn parse_key_item(item: &str) -> KeyItem {
    let plain_item = || KeyItem {
        key: String::new(),
        action: item.to_string(),
        location: None,
    };
    let Some(body) = item.strip_prefix('`') else {
        return plain_item();
    };
    let Some((key, after)) = body.split_once('`') else {
        return plain_item();
    };
    if key.is_empty() {
        return plain_item();
    }
    let (action, location) = split_location(after.trim());
    KeyItem {
        key: key.to_string(),
        action: action.to_string(),
        location: location.map(str::to_string),
    }
}

fn split_location(text: &str) -> (&str, Option<&str>) {
    let Some(inner) = text.strip_suffix(')') else {
        return (text, None);
    };
    let Some(open) = inner.rfind('(') else {
        return (text, None);
    };
    let location = inner[open + 1..].trim();
    match location.is_empty() {
        true => (text, None),
        false => (text[..open].trim_end(), Some(location)),
    }
}
