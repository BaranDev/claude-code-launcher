use crate::color::Rgb;
use crate::features::panel::Rows;
use crate::features::whats_new::flow::{
    Piece, TokenBuilder, key_cap_text, pad_cells, push_flow, read_tokens,
};
use crate::skin::Colors;
use crate::term::{BOLD, Painter};
use crate::text;
use crate::updates::changelog::{Release, Section};
use crate::updates::changelog_markup::{KeyItem, parse_key_item, parse_spans, strip_bullet};

pub fn push_release_body(rows: &mut Rows, painter: &Painter, colors: &Colors, release: &Release) {
    for section in release
        .sections
        .iter()
        .filter(|section| !is_keys_section(section))
    {
        push_section(rows, painter, colors, section);
    }
    if release.sections.iter().any(is_keys_section) {
        push_keys_strip(rows, painter, colors, &keys_items(release));
    }
}

fn is_keys_section(section: &Section) -> bool {
    section
        .title
        .as_deref()
        .is_some_and(|title| title.eq_ignore_ascii_case("keys"))
}

fn keys_items(release: &Release) -> Vec<String> {
    release
        .sections
        .iter()
        .filter(|section| is_keys_section(section))
        .flat_map(|section| section.items.clone())
        .collect()
}

fn push_section(rows: &mut Rows, painter: &Painter, colors: &Colors, section: &Section) {
    match section.title.as_deref() {
        None => push_plain_items(rows, colors, &section.items),
        Some(title) => {
            rows.push_blank();
            push_section_header(rows, painter, colors, title);
            for item in &section.items {
                push_titled_item(rows, painter, colors, title, item);
            }
        }
    }
}

fn push_plain_items(rows: &mut Rows, colors: &Colors, items: &[String]) {
    for line in items {
        match line.strip_prefix("- ") {
            Some(item) => rows.push_hanging(colors.text, "- ", item),
            None => rows.push_hanging(colors.dim, "", line),
        }
    }
}

fn section_icon(title: &str, painter: &Painter) -> &'static str {
    match (title.to_ascii_lowercase().as_str(), painter.is_unicode()) {
        ("highlights", true) => "★",
        ("highlights", false) => "*",
        ("new", true) => "✦",
        ("new", false) => "+",
        ("fixes", true) => "✔",
        ("fixes", false) => "v",
        (_, true) => "▸",
        (_, false) => ">",
    }
}

fn section_color(title: &str, colors: &Colors) -> Rgb {
    match title.to_ascii_lowercase().as_str() {
        "highlights" => colors.accent,
        "new" => colors.label,
        "fixes" => colors.dim,
        _ => colors.pointer,
    }
}

fn item_color(title: &str, colors: &Colors) -> Rgb {
    match title.to_ascii_lowercase().as_str() {
        "highlights" => colors.accent,
        "fixes" => colors.dim,
        _ => colors.text,
    }
}

fn is_highlight_title(title: &str) -> bool {
    title.eq_ignore_ascii_case("highlights")
}

pub fn key_style(painter: &Painter, colors: &Colors) -> String {
    match painter.is_unicode() {
        true => format!(
            "{}{}{BOLD}",
            painter.bg(colors.highlight_bg),
            painter.fg(colors.accent)
        ),
        false => format!("{}{BOLD}", painter.fg(colors.accent)),
    }
}

fn piece_style(piece: Piece, base: Rgb, painter: &Painter, colors: &Colors) -> String {
    match piece {
        Piece::Plain => painter.fg(base),
        Piece::Key => key_style(painter, colors),
        Piece::Strong => format!("{}{BOLD}", painter.fg(colors.accent)),
        Piece::Note => painter.fg(colors.dim),
    }
}

fn push_section_header(rows: &mut Rows, painter: &Painter, colors: &Colors, title: &str) {
    let text = format!("{} {}", section_icon(title, painter), title.to_uppercase());
    let mut line = rows.start_line();
    line.push(
        &format!("{}{BOLD}", painter.fg(section_color(title, colors))),
        &text,
    );
    rows.push_line(line);
}

fn push_titled_item(rows: &mut Rows, painter: &Painter, colors: &Colors, title: &str, item: &str) {
    let base = item_color(title, colors);
    let style_of = |piece: Piece| piece_style(piece, base, painter, colors);
    let (lead, indent) = match is_highlight_title(title) {
        true => (Vec::new(), 0),
        false => (vec![(style_of(Piece::Plain), "- ".to_string())], 2),
    };
    let tokens = read_tokens(&parse_spans(strip_bullet(item)), painter);
    push_flow(rows, &lead, indent, tokens, &style_of);
}

fn push_keys_strip(rows: &mut Rows, painter: &Painter, colors: &Colors, items: &[String]) {
    rows.push_blank();
    push_strip_rule(rows, painter, colors);
    let keys: Vec<KeyItem> = items
        .iter()
        .map(|item| parse_key_item(strip_bullet(item)))
        .collect();
    let cap_width = keys
        .iter()
        .map(|key| text::width(&key_cap_text(painter, &key.key)))
        .max()
        .unwrap_or(0);
    for key in &keys {
        push_key_row(rows, painter, colors, key, cap_width);
    }
}

fn push_strip_rule(rows: &mut Rows, painter: &Painter, colors: &Colors) {
    let rule = match painter.is_unicode() {
        true => "─",
        false => "-",
    };
    let prefix = format!("{rule}{rule} NEW KEYS ");
    let fill = rule.repeat(rows.width.saturating_sub(text::width(&prefix)));
    let mut line = rows.start_line();
    line.push(&format!("{}{BOLD}", painter.fg(colors.label)), &prefix);
    line.push(&painter.fg(colors.dim), &fill);
    rows.push_line(line);
}

fn push_key_row(
    rows: &mut Rows,
    painter: &Painter,
    colors: &Colors,
    key: &KeyItem,
    cap_width: usize,
) {
    let style_of = |piece: Piece| piece_style(piece, colors.text, painter, colors);
    let cap = pad_cells(&key_cap_text(painter, &key.key), cap_width);
    let lead = vec![
        (key_style(painter, colors), cap),
        (style_of(Piece::Plain), " ".to_string()),
    ];
    let mut tokens = read_tokens(&parse_spans(&key.action), painter);
    if let Some(location) = &key.location {
        let mut note = TokenBuilder::default();
        note.gap();
        note.words(Piece::Note, &format!("in {location}"));
        tokens.extend(note.finish());
    }
    push_flow(rows, &lead, cap_width + 1, tokens, &style_of);
}
