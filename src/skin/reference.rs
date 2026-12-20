use toml::{Table, Value};

use super::BUILTIN_SKIN_TOML;
use super::schema::{Field, FieldKind, LAYER_TYPE_NAMES, fallback_default};
use super::schema::{list_fields, list_layer_fields};

fn format_count(count: usize) -> String {
    match count {
        1 => "1 color".to_string(),
        _ => format!("{count} colors"),
    }
}

fn describe_color_list(min: usize, max: usize) -> String {
    match (min == max, max == usize::MAX) {
        (true, _) => format!(
            "List of exactly {} written as `#RRGGBB`.",
            format_count(min)
        ),
        (false, true) => format!(
            "List of colors written as `#RRGGBB`, at least {} and no upper limit.",
            format_count(min)
        ),
        (false, false) => format!(
            "List of colors written as `#RRGGBB`, from {min} to {}.",
            format_count(max)
        ),
    }
}

fn describe_choice(options: &[&str]) -> String {
    let quoted: Vec<String> = options.iter().map(|option| format!("`{option}`")).collect();
    format!("One of {}.", quoted.join(", "))
}

fn describe_kind(kind: &FieldKind) -> String {
    match kind {
        FieldKind::Color => "Color written as `#RRGGBB`.".to_string(),
        FieldKind::ColorList { min, max } => describe_color_list(*min, *max),
        FieldKind::Text { max } => format!("Text of up to {max} characters."),
        FieldKind::Number { min, max, step } => {
            format!("Number from {min} to {max} in steps of {step}.")
        }
        FieldKind::NumberPair { min, max, step } => {
            format!("Two numbers `[x, y]`, each from {min} to {max} in steps of {step}.")
        }
        FieldKind::Peaks => "List of `[position, height]` pairs, each from 0 to 1.".to_string(),
        FieldKind::Choice(options) => describe_choice(options),
        FieldKind::Switch => "`true` or `false`.".to_string(),
        FieldKind::Image => "File name of a PNG, such as `\"logo.png\"`.".to_string(),
        FieldKind::Glyph => "A single character that takes one cell.".to_string(),
        FieldKind::GlyphList => "List of single characters, one per frame.".to_string(),
        FieldKind::Layers => "List of `[[layer]]` tables.".to_string(),
    }
}

fn read_builtin_root() -> Option<Value> {
    BUILTIN_SKIN_TOML.parse::<Table>().ok().map(Value::Table)
}

fn find_builtin_value(path: &str) -> Option<Value> {
    let root = read_builtin_root()?;
    path.split('.')
        .try_fold(&root, |node, key| node.get(key))
        .cloned()
}

fn find_builtin_layer_value(layer_type: &str, key: &str) -> Option<Value> {
    let root = read_builtin_root()?;
    root.get("layer")?
        .as_array()?
        .iter()
        .find(|layer| layer.get("type").and_then(Value::as_str) == Some(layer_type))?
        .get(key)
        .cloned()
}

fn describe_default(found: Option<Value>, fallback: Option<&str>) -> String {
    match (found, fallback) {
        (Some(Value::String(text)), _) if text.is_empty() => {
            "Not set unless the skin sets it.".to_string()
        }
        (Some(value), _) => format!("Default `{value}`."),
        (None, Some("")) | (None, None) => "Not set unless the skin sets it.".to_string(),
        (None, Some(text)) => format!("Default `{text}`."),
    }
}

fn describe_field(field: &Field, default: String) -> String {
    format!(
        "- `{}` ({}). {} {} {}\n",
        field.path,
        field.label,
        describe_kind(&field.kind),
        field.help,
        default
    )
}

fn find_section(path: &str) -> &str {
    match path.split_once('.') {
        Some((section, _)) => section,
        None => "file",
    }
}

fn write_global_fields(out: &mut String) {
    let mut current = "";
    for field in list_fields() {
        let section = find_section(field.path);
        if section != current {
            out.push_str(&format!("\n## Section `{section}`\n\n"));
            current = section;
        }
        let default =
            describe_default(find_builtin_value(field.path), fallback_default(field.path));
        out.push_str(&describe_field(field, default));
    }
}

fn write_layer_fields(out: &mut String) {
    for layer_type in LAYER_TYPE_NAMES {
        out.push_str(&format!("\n## Layer type `{layer_type}`\n\n"));
        for field in list_layer_fields(layer_type) {
            let default = describe_layer_default(layer_type, field);
            out.push_str(&describe_field(field, default));
        }
    }
}

fn describe_layer_default(layer_type: &str, field: &Field) -> String {
    match field.path {
        "type" => format!("Must be `\"{layer_type}\"`."),
        key => describe_default(
            find_builtin_layer_value(layer_type, key),
            fallback_default(&format!("layer.{layer_type}.{key}")),
        ),
    }
}

pub fn render_reference() -> String {
    let mut out = String::from(
        "# Skin reference\n\nEvery key is optional and a missing key uses the default shown here. Sections are TOML tables such as `[colors]`. Layer fields go inside `[[layer]]` tables. Pictures are named in `file` style keys and live in the skin folder or in the `[images]` table of a package.\n",
    );
    write_global_fields(&mut out);
    write_layer_fields(&mut out);
    out
}
