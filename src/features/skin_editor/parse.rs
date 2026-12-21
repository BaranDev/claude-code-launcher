use toml::Value;

use crate::color::Rgb;
use crate::skin::{FieldKind, MAX_LIST_ITEMS};
use crate::text;

fn format_color(color: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2)
}

fn parse_color(input: &str) -> Result<String, String> {
    Rgb::from_hex(input.trim())
        .map(format_color)
        .ok_or_else(|| "Not a color. Write it like #FF2A6D.".to_string())
}

fn exact(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

fn build_number(value: f64, step: f32) -> Value {
    match step.fract() == 0.0 {
        true => Value::Integer(value.round() as i64),
        false => Value::Float(value),
    }
}

fn snap_number(input: &str, limits: (f32, f32, f32)) -> Result<f64, String> {
    let (min, max, step) = (exact(limits.0), exact(limits.1), exact(limits.2));
    let typed = input
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| "Not a number.".to_string())?;
    let snapped = min + ((typed.clamp(min, max) - min) / step).round() * step;
    Ok((snapped.clamp(min, max) * 1e6).round() / 1e6)
}

fn parse_number(input: &str, limits: (f32, f32, f32)) -> Result<Value, String> {
    Ok(build_number(snap_number(input, limits)?, limits.2))
}

fn parse_number_pair(input: &str, limits: (f32, f32, f32)) -> Result<Value, String> {
    let parts: Vec<&str> = input.split(',').collect();
    let [first, second] = parts.as_slice() else {
        return Err("Type two numbers separated by a comma.".to_string());
    };
    let pair = [first, second]
        .into_iter()
        .map(|part| snap_number(part, limits).map(|number| build_number(number, limits.2)))
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(Value::Array(pair))
}

fn split_items(input: &str) -> Vec<&str> {
    input
        .split(|glyph: char| glyph == ',' || glyph.is_whitespace())
        .filter(|item| !item.is_empty())
        .collect()
}

fn parse_peaks(input: &str) -> Result<Value, String> {
    let limits = (0.0, 1.0, 0.0001);
    let numbers = split_items(input)
        .into_iter()
        .map(|item| snap_number(item, limits))
        .collect::<Result<Vec<f64>, String>>()?;
    if numbers.len() % 2 != 0 {
        return Err("Type pairs of position and height.".to_string());
    }
    if numbers.len() > MAX_LIST_ITEMS * 2 {
        return Err(format!("Give {MAX_LIST_ITEMS} pairs at most."));
    }
    let pairs = numbers
        .chunks(2)
        .map(|pair| Value::Array(pair.iter().map(|number| Value::Float(*number)).collect()))
        .collect();
    Ok(Value::Array(pairs))
}

fn is_one_cell(item: &str) -> bool {
    let is_single = item.chars().count() == 1;
    is_single && !item.chars().any(char::is_control) && text::width(item) == 1
}

fn parse_glyph(input: &str) -> Result<Value, String> {
    match is_one_cell(input) {
        true => Ok(Value::String(input.to_string())),
        false => Err("Type one character that fits one cell.".to_string()),
    }
}

fn parse_glyph_list(input: &str) -> Result<Value, String> {
    let items = split_items(input);
    let is_valid = !items.is_empty() && items.iter().all(|item| is_one_cell(item));
    if !is_valid {
        return Err("Type single characters separated by commas or spaces.".to_string());
    }
    if items.len() > MAX_LIST_ITEMS {
        return Err(format!("Give {MAX_LIST_ITEMS} characters at most."));
    }
    Ok(Value::Array(
        items
            .into_iter()
            .map(|item| Value::String(item.to_string()))
            .collect(),
    ))
}

fn explain_color_count(min: usize, max: usize) -> String {
    match min == max {
        true => format!("Give exactly {min}."),
        false => format!("Give {min} to {max}."),
    }
}

fn parse_color_list(input: &str, min: usize, max: usize) -> Result<Value, String> {
    let colors = input
        .split(',')
        .map(parse_color)
        .collect::<Result<Vec<String>, String>>()?;
    if !(min..=max).contains(&colors.len()) {
        return Err(explain_color_count(min, max));
    }
    Ok(Value::Array(
        colors.into_iter().map(Value::String).collect(),
    ))
}

fn parse_text(input: &str, max: usize) -> Result<Value, String> {
    match input.chars().count() <= max {
        true => Ok(Value::String(input.to_string())),
        false => Err(format!("Too long, {max} characters at most.")),
    }
}

fn parse_choice(input: &str, options: &[&str]) -> Result<Value, String> {
    let chosen = input.trim();
    match options.contains(&chosen) {
        true => Ok(Value::String(chosen.to_string())),
        false => Err(format!("Pick one of {}.", options.join(", "))),
    }
}

fn parse_switch(input: &str) -> Result<Value, String> {
    match input.trim() {
        "true" => Ok(Value::Boolean(true)),
        "false" => Ok(Value::Boolean(false)),
        _ => Err("Type true or false.".to_string()),
    }
}

pub fn parse_input(kind: &FieldKind, input: &str) -> Result<Value, String> {
    match *kind {
        FieldKind::Color => parse_color(input).map(Value::String),
        FieldKind::ColorList { min, max } => parse_color_list(input, min, max),
        FieldKind::Text { max } => parse_text(input, max),
        FieldKind::Number { min, max, step } => parse_number(input, (min, max, step)),
        FieldKind::NumberPair { min, max, step } => parse_number_pair(input, (min, max, step)),
        FieldKind::Peaks => parse_peaks(input),
        FieldKind::Choice(options) => parse_choice(input, options),
        FieldKind::Switch => parse_switch(input),
        FieldKind::Glyph => parse_glyph(input),
        FieldKind::GlyphList => parse_glyph_list(input),
        FieldKind::Image => Err("Import a picture instead of typing a file name.".to_string()),
        FieldKind::Layers => Err("Layers change through the layer commands.".to_string()),
    }
}
