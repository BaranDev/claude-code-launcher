use toml::{Table, Value};

use super::tidy::tidy_layer;
use super::{
    Layer, SkinIssue, closest_key, decode_table, issue, join_path, model, report_unknown_keys,
};

pub(super) const MAX_LAYERS: usize = 32;
const LAYER_TYPES: [&str; 9] = [
    "sky",
    "stars",
    "meteors",
    "sun",
    "mountains",
    "horizon",
    "grid",
    "title",
    "image",
];

pub(super) fn layer_keys(layer_type: &str) -> &'static [&'static str] {
    match layer_type {
        "sky" => &["type", "colors"],
        "stars" => &["type", "density", "twinkle", "parallax"],
        "meteors" => &["type", "every_s", "parallax", "trail"],
        "sun" => &["type", "size", "stripes", "colors", "glow"],
        "mountains" => &["type", "peaks", "color", "rim", "shade"],
        "horizon" => &["type", "color", "pulse"],
        "title" => &["type", "chrome"],
        "grid" => &["type", "color", "floor", "speed"],
        "image" => &[
            "type", "file", "anchor", "offset", "scale", "frames", "fps", "scroll", "parallax",
        ],
        _ => &["type"],
    }
}

pub(super) fn read_layers(table: &Table, issues: &mut Vec<SkinIssue>) -> Vec<Layer> {
    let Some(value) = table.get("layer") else {
        return model::default_layers();
    };
    let Some(items) = value.as_array() else {
        issues.push(issue("layer", "expected [[layer]] entries".to_string()));
        return model::default_layers();
    };
    if items.len() > MAX_LAYERS {
        issues.push(issue(
            "layer",
            format!(
                "{} layers found, only the first {MAX_LAYERS} are used",
                items.len()
            ),
        ));
    }
    items
        .iter()
        .take(MAX_LAYERS)
        .enumerate()
        .filter_map(|(index, item)| read_layer(item, &format!("layer[{index}]"), issues))
        .collect()
}

pub(super) fn read_layer(item: &Value, path: &str, issues: &mut Vec<SkinIssue>) -> Option<Layer> {
    let Some(table) = item.as_table() else {
        issues.push(issue(path, "expected a [[layer]] table".to_string()));
        return None;
    };
    let Some(layer_type) = table.get("type").and_then(Value::as_str) else {
        issues.push(issue(
            path,
            "the layer has no `type`, so it is skipped".to_string(),
        ));
        return None;
    };
    if !LAYER_TYPES.contains(&layer_type) {
        let hint = closest_key(layer_type, &LAYER_TYPES)
            .map(|candidate| format!(", did you mean `{candidate}`?"))
            .unwrap_or_default();
        issues.push(issue(
            &join_path(path, "type"),
            format!("unknown layer type `{layer_type}`{hint}, the layer is skipped"),
        ));
        return None;
    }
    report_unknown_keys(table, path, layer_keys(layer_type), issues);
    let layer = decode_table::<Layer>(table, path, &["type"], issues)?;
    match &layer {
        Layer::Image(image) if image.file.is_empty() => {
            issues.push(issue(
                path,
                "an image layer needs a `file`, so it is skipped".to_string(),
            ));
            None
        }
        _ => Some(tidy_layer(layer, path, issues)),
    }
}
