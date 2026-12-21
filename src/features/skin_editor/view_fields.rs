use toml::Value;

use crate::color::Rgb;
use crate::skin::FieldKind;
use crate::term::{ColorMode, Painter};

fn format_number(number: f64) -> String {
    let rounded = (number * 1e6).round() / 1e6;
    format!("{rounded}")
}

fn join_items(items: &[Value], separator: &str) -> String {
    items
        .iter()
        .map(format_item)
        .collect::<Vec<_>>()
        .join(separator)
}

fn format_item(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => format_number(*number),
        Value::Boolean(flag) => flag.to_string(),
        Value::Array(items) => join_items(items, " "),
        other => other.to_string(),
    }
}

pub fn format_input_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => join_items(items, ", "),
        Some(other) => format_item(other),
        None => String::new(),
    }
}

fn describe_flag(flag: bool) -> &'static str {
    match flag {
        true => "on",
        false => "off",
    }
}

pub fn format_shown_value(value: Option<&Value>, kind: &FieldKind) -> String {
    match (value, kind) {
        (None, _) => "not set".to_string(),
        (Some(Value::Boolean(flag)), _) => describe_flag(*flag).to_string(),
        (Some(Value::String(text)), FieldKind::Image) if text.is_empty() => "none".to_string(),
        (Some(Value::String(text)), _) if text.is_empty() => "empty".to_string(),
        (Some(other), _) => format_input_text(Some(other)),
    }
}

pub fn list_swatch_colors(value: Option<&Value>, kind: &FieldKind) -> Vec<Rgb> {
    let texts: Vec<&str> = match (value, kind) {
        (Some(Value::String(text)), FieldKind::Color) => vec![text.as_str()],
        (Some(Value::Array(items)), FieldKind::ColorList { .. }) => {
            items.iter().filter_map(Value::as_str).collect()
        }
        _ => Vec::new(),
    };
    texts.into_iter().filter_map(Rgb::from_hex).collect()
}

pub fn can_show_swatches(painter: &Painter) -> bool {
    painter.is_unicode() && painter.color_mode() != ColorMode::Palette16
}
