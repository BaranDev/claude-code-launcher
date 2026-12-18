mod model;

use std::path::{Component, Path, PathBuf};

use serde::de::DeserializeOwned;
use toml::{Table, Value};

pub use model::{
    Anchor, Colors, Header, ImageLayer, Layer, Logo, Scale, SceneSettings, Skin, SkinIssue, Texts,
    Tint,
};

const MAX_LAYERS: usize = 32;
const MAX_LOGO_SIZE: u8 = 20;
const TOP_KEYS: [&str; 9] = [
    "name", "author", "format", "colors", "text", "logo", "header", "scene", "layer",
];
const COLORS_KEYS: [&str; 16] = [
    "background",
    "text",
    "dim",
    "accent",
    "highlight_bg",
    "border_list",
    "border_search",
    "border_details",
    "border_footer",
    "label",
    "pointer",
    "scrollbar",
    "ghost",
    "neon",
    "project",
    "age",
];
const TEXT_KEYS: [&str; 7] = [
    "title",
    "title_image",
    "brand",
    "greeting_morning",
    "greeting_afternoon",
    "greeting_evening",
    "greeting_night",
];
const LOGO_KEYS: [&str; 4] = ["file", "size", "tint", "shadow"];
const HEADER_KEYS: [&str; 1] = ["image"];
const SCENE_KEYS: [&str; 1] = ["horizon"];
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

pub fn builtin_skin() -> Skin {
    parse_skin(include_str!("../../skins/synthwave/skin.toml"), None).0
}

pub fn parse_skin(toml_text: &str, dir: Option<PathBuf>) -> (Skin, Vec<SkinIssue>) {
    let mut issues = Vec::new();
    let table = match toml_text.parse::<Table>() {
        Ok(table) => table,
        Err(error) => {
            issues.push(issue(
                "",
                format!("the file is not valid TOML: {}", error.message()),
            ));
            Table::new()
        }
    };
    report_unknown_keys(&table, "", &TOP_KEYS, &mut issues);
    let skin = Skin {
        name: read_text(&table, "name", "Unnamed", &mut issues),
        author: read_text(&table, "author", "", &mut issues),
        colors: read_section(&table, "colors", &COLORS_KEYS, &mut issues),
        text: read_section(&table, "text", &TEXT_KEYS, &mut issues),
        logo: tidy_logo(
            read_section(&table, "logo", &LOGO_KEYS, &mut issues),
            &mut issues,
        ),
        header: read_section(&table, "header", &HEADER_KEYS, &mut issues),
        scene: read_section(&table, "scene", &SCENE_KEYS, &mut issues),
        layers: read_layers(&table, &mut issues),
        dir,
    };
    (skin, issues)
}

pub fn resolve_skin_path(skin_dir: &Path, file: &str) -> Result<PathBuf, String> {
    let segments: Vec<&str> = file.split(['/', '\\']).collect();
    if file.is_empty() || segments[0].is_empty() || Path::new(file).is_absolute() {
        return Err(format!("`{file}` must be a path inside the skin folder"));
    }
    let has_bad_segment = segments
        .iter()
        .any(|part| *part == ".." || part.contains(':'));
    let has_bad_component = Path::new(file).components().any(|part| {
        matches!(
            part,
            Component::ParentDir | Component::Prefix(_) | Component::RootDir
        )
    });
    if has_bad_segment || has_bad_component {
        return Err(format!("`{file}` must stay inside the skin folder"));
    }
    let root = skin_dir
        .canonicalize()
        .map_err(|error| format!("cannot open the skin folder: {error}"))?;
    let target = root
        .join(segments.join("/"))
        .canonicalize()
        .map_err(|_| format!("`{file}` was not found in the skin folder"))?;
    match target.starts_with(&root) {
        true => Ok(target),
        false => Err(format!("`{file}` points outside the skin folder")),
    }
}

fn issue(path: &str, message: String) -> SkinIssue {
    SkinIssue {
        path: path.to_string(),
        message,
    }
}

fn join_path(parent: &str, key: &str) -> String {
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

fn closest_key<'a>(key: &str, known: &[&'a str]) -> Option<&'a str> {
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

fn report_unknown_keys(table: &Table, parent: &str, known: &[&str], issues: &mut Vec<SkinIssue>) {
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

fn read_section<T: DeserializeOwned + Default>(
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

fn decode_table<T: DeserializeOwned>(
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

fn tidy_logo(mut logo: Logo, issues: &mut Vec<SkinIssue>) -> Logo {
    if logo.file.as_deref() == Some("") {
        logo.file = None;
    }
    let clamped = logo.size.clamp(1, MAX_LOGO_SIZE);
    if clamped != logo.size {
        issues.push(issue(
            "logo.size",
            format!(
                "{} is out of range, using {clamped} (allowed 1 to {MAX_LOGO_SIZE})",
                logo.size
            ),
        ));
        logo.size = clamped;
    }
    logo
}

fn layer_keys(layer_type: &str) -> &'static [&'static str] {
    match layer_type {
        "sky" => &["type", "colors"],
        "stars" => &["type", "density", "twinkle", "parallax"],
        "meteors" => &["type", "every_s", "parallax"],
        "sun" => &["type", "size", "stripes", "colors", "glow"],
        "mountains" => &["type", "peaks", "color", "rim"],
        "horizon" => &["type", "color", "pulse"],
        "grid" => &["type", "color", "floor", "speed"],
        "image" => &[
            "type", "file", "anchor", "offset", "scale", "frames", "fps", "scroll", "parallax",
        ],
        _ => &["type"],
    }
}

fn read_layers(table: &Table, issues: &mut Vec<SkinIssue>) -> Vec<Layer> {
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

fn read_layer(item: &Value, path: &str, issues: &mut Vec<SkinIssue>) -> Option<Layer> {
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
        _ => Some(layer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;

    fn issue_for<'a>(issues: &'a [SkinIssue], path: &str) -> &'a SkinIssue {
        issues
            .iter()
            .find(|found| found.path == path)
            .unwrap_or_else(|| panic!("no issue at {path}: {issues:?}"))
    }

    #[test]
    fn builtin_skin_parses_without_issues() {
        let (skin, issues) = parse_skin(include_str!("../../skins/synthwave/skin.toml"), None);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(skin.layers.len(), 8);
    }

    #[test]
    fn empty_file_equals_builtin_defaults() {
        let (empty, issues) = parse_skin("", None);
        let builtin = builtin_skin();
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(empty.colors, builtin.colors);
        assert_eq!(empty.text, builtin.text);
        assert_eq!(empty.logo, builtin.logo);
        assert_eq!(empty.layers, builtin.layers);
        assert_eq!(builtin.dir, None);
    }

    #[test]
    fn bad_values_fall_back_with_issue() {
        let (skin, issues) = parse_skin("[colors]\ntext = \"pink\"\naccent = \"#000000\"\n", None);
        assert_eq!(skin.colors.text, Colors::default().text);
        assert_eq!(skin.colors.accent, Rgb(0, 0, 0));
        issue_for(&issues, "colors.text");
    }

    #[test]
    fn unknown_key_suggests_fix() {
        let (_, issues) = parse_skin("[colour]\ntext = \"#FFFFFF\"\n", None);
        assert!(
            issue_for(&issues, "colour")
                .message
                .contains("did you mean `colors`")
        );
        let (_, issues) = parse_skin("[colors]\nbackgrund = \"#000000\"\n", None);
        assert!(
            issue_for(&issues, "colors.backgrund")
                .message
                .contains("did you mean `background`")
        );
    }

    #[test]
    fn parses_image_layer() {
        let text = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\nscale = 2.5\nframes = 4\nanchor = \"bottom-left\"\n";
        let (skin, issues) = parse_skin(text, None);
        assert!(issues.is_empty(), "{issues:?}");
        let Layer::Image(image) = &skin.layers[0] else {
            panic!("expected an image layer");
        };
        assert_eq!(image.scale, Scale::Factor(2.5));
        assert_eq!(image.frames, 4);
        assert_eq!(image.anchor, Anchor::BottomLeft);
        assert_eq!(image.file, "ship.png");
    }

    #[test]
    fn scale_accepts_names_and_rejects_nonsense() {
        let named = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = \"fill\"\n";
        let Layer::Image(image) = &parse_skin(named, None).0.layers[0] else {
            panic!("expected an image layer");
        };
        assert_eq!(image.scale, Scale::Fill);
        let bad = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = \"huge\"\n";
        let (skin, issues) = parse_skin(bad, None);
        issue_for(&issues, "layer[0].scale");
        let Layer::Image(image) = &skin.layers[0] else {
            panic!("expected an image layer");
        };
        assert_eq!(image.scale, Scale::Pixel);
    }

    #[test]
    fn logo_size_is_clamped() {
        let (skin, issues) = parse_skin("[logo]\nsize = 64\n", None);
        assert_eq!(skin.logo.size, 20);
        issue_for(&issues, "logo.size");
    }

    #[test]
    fn rejects_escaping_paths() {
        let dir = tempfile::tempdir().unwrap();
        assert!(resolve_skin_path(dir.path(), "../x.png").is_err());
        assert!(resolve_skin_path(dir.path(), "a/../../x.png").is_err());
        assert!(resolve_skin_path(dir.path(), "C:/Windows/win.ini").is_err());
        assert!(resolve_skin_path(dir.path(), "/etc/passwd").is_err());
        assert!(resolve_skin_path(dir.path(), "\\x.png").is_err());
    }

    #[test]
    fn resolves_files_inside_the_skin_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("art")).unwrap();
        std::fs::write(dir.path().join("art").join("ship.png"), b"x").unwrap();
        let resolved = resolve_skin_path(dir.path(), "art/ship.png").unwrap();
        assert!(resolved.ends_with("ship.png"));
        assert!(resolve_skin_path(dir.path(), "missing.png").is_err());
    }

    #[test]
    fn too_many_layers_is_an_issue() {
        let text = "[[layer]]\ntype = \"title\"\n".repeat(33);
        let (skin, issues) = parse_skin(&text, None);
        assert_eq!(skin.layers.len(), 32);
        issue_for(&issues, "layer");
    }

    #[test]
    fn broken_layers_are_skipped_with_issues() {
        let text = "[[layer]]\ntype = \"sunn\"\n[[layer]]\ntype = \"image\"\n[[layer]]\nsize = 1\n[[layer]]\ntype = \"sun\"\nsize = \"big\"\nstripes = false\n";
        let (skin, issues) = parse_skin(text, None);
        assert_eq!(skin.layers.len(), 1);
        assert!(
            issue_for(&issues, "layer[0].type")
                .message
                .contains("did you mean `sun`")
        );
        issue_for(&issues, "layer[1]");
        issue_for(&issues, "layer[2]");
        issue_for(&issues, "layer[3].size");
        let Layer::Sun { size, stripes, .. } = &skin.layers[0] else {
            panic!("expected a sun layer");
        };
        assert_eq!(*size, 0.14);
        assert!(!stripes);
    }

    #[test]
    fn invalid_toml_gives_the_default_skin_and_one_issue() {
        let (skin, issues) = parse_skin("[colors\n", None);
        assert_eq!(issues.len(), 1);
        assert_eq!(skin.layers, builtin_skin().layers);
    }
}
