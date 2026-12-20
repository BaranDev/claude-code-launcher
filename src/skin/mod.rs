mod active;
mod base64;
mod builtin;
#[cfg(test)]
mod builtin_tests;
pub mod cache;
#[cfg(test)]
mod check_tests;
mod commands;
mod derived;
mod entry;
mod file;
#[cfg(test)]
mod file_tests;
pub mod image;
mod model;
mod pack;
#[cfg(test)]
mod pack_tests;
mod reference;
mod schema;
#[cfg(test)]
mod schema_tests;
mod sections;
mod sections_model;
#[cfg(test)]
mod sections_tests;
pub mod skill;
#[cfg(test)]
mod skill_tests;
pub mod terminal_pictures;
#[cfg(test)]
pub(crate) mod test_png;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::color::Rgb;

pub use model::{
    Anchor, Colors, Header, ImageLayer, Layer, Logo, Scale, SceneSettings, Skin, SkinIssue, Texts,
    Tint,
};
pub use sections_model::{Glyphs, Motion, TabMarks, TerminalLook, TerminalScheme};

pub use active::{load_skin, try_load_skin};
pub use base64::{decode_base64, encode_base64};
pub use builtin::{
    find_builtin_skin_bytes, is_builtin_skin_name, list_builtin_skins, load_builtin_skin,
    read_builtin_author,
};
pub use commands::{check_skin, list_skins, new_skin};
pub use derived::{read_tab_marks, write_tab_marks};
pub use entry::SkinEntry;
pub use file::{
    load_skin_package, load_skin_package_bytes, read_skin_package_summary, write_skin_package,
};
pub use image::{ImageSet, Rgba, Sprite};
pub use pack::{find_name_clash, load_skin_target, pack_skin, unpack_skin, use_skin};
pub use reference::render_reference;
pub use schema::{Field, FieldKind, list_fields, list_layer_fields};

const MAX_LAYERS: usize = 32;
const MAX_LOGO_SIZE: u8 = 20;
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

pub const BUILTIN_SKIN_NAME: &str = "synthwave";
pub const BUILTIN_SKIN_TOML: &str = include_str!("../../skins/synthwave/skin.toml");
pub const BUILTIN_LOGO_PNG: &[u8] = include_bytes!("../../skins/synthwave/logo.png");

pub fn builtin_skin() -> Skin {
    parse_skin(BUILTIN_SKIN_TOML, None).0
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
    report_unknown_keys(
        &table,
        "",
        &[
            "name", "author", "format", "colors", "text", "logo", "header", "scene", "layer",
            "images", "tab", "glyphs", "intro", "outro", "terminal",
        ],
        &mut issues,
    );
    let skin = Skin {
        name: read_clean_text(&table, "name", "Unnamed", &mut issues),
        author: read_clean_text(&table, "author", "", &mut issues),
        colors: tidy_colors(
            read_section(
                &table,
                "colors",
                &[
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
                    "shadow",
                    "neon",
                    "project",
                    "age",
                ],
                &mut issues,
            ),
            &mut issues,
        ),
        text: sections::tidy_texts(
            read_section(
                &table,
                "text",
                &[
                    "title",
                    "title_image",
                    "brand",
                    "greeting_morning",
                    "greeting_afternoon",
                    "greeting_evening",
                    "greeting_night",
                ],
                &mut issues,
            ),
            &mut issues,
        ),
        logo: tidy_logo(
            read_section(
                &table,
                "logo",
                &["file", "size", "tint", "shadow"],
                &mut issues,
            ),
            &mut issues,
        ),
        header: read_section(&table, "header", &["image"], &mut issues),
        scene: tidy_scene(
            read_section(&table, "scene", &["horizon"], &mut issues),
            &mut issues,
        ),
        layers: read_layers(&table, &mut issues),
        tab: sections::read_tab(&table, &mut issues),
        glyphs: sections::read_glyphs(&table, &mut issues),
        intro: sections::read_motion(
            &table,
            "intro",
            Motion::default_intro(),
            sections::INTRO_TEXT_KEYS,
            &mut issues,
        ),
        outro: sections::read_motion(
            &table,
            "outro",
            Motion::default_outro(),
            sections::OUTRO_TEXT_KEYS,
            &mut issues,
        ),
        terminal: sections::read_terminal(&table, &mut issues),
        images: BTreeMap::new(),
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

fn read_clean_text(
    table: &Table,
    key: &str,
    fallback: &str,
    issues: &mut Vec<SkinIssue>,
) -> String {
    let mut text = read_text(table, key, fallback, issues);
    sections::strip_controls(&mut text, false, key, issues);
    text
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
        "title" => &["type", "chrome"],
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
        _ => Some(tidy_layer(layer, path, issues)),
    }
}

fn fix_number(
    value: &mut f32,
    default: f32,
    range: (f32, f32),
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    if !value.is_finite() {
        issues.push(issue(path, format!("not a usable number, using {default}")));
        *value = default;
        return;
    }
    let clamped = value.clamp(range.0, range.1);
    if clamped != *value {
        issues.push(issue(
            path,
            format!(
                "{value} is out of range, using {clamped} (allowed {} to {})",
                range.0, range.1
            ),
        ));
        *value = clamped;
    }
}

fn fix_gradient(colors: &mut Vec<Rgb>, default: Vec<Rgb>, path: &str, issues: &mut Vec<SkinIssue>) {
    if colors.is_empty() {
        issues.push(issue(
            path,
            "needs at least one color, using the default".to_string(),
        ));
        *colors = default;
    }
}

fn tidy_colors(mut colors: Colors, issues: &mut Vec<SkinIssue>) -> Colors {
    fix_gradient(
        &mut colors.neon,
        Colors::default().neon,
        "colors.neon",
        issues,
    );
    fix_gradient(
        &mut colors.project,
        Colors::default().project,
        "colors.project",
        issues,
    );
    colors
}

fn tidy_scene(mut scene: SceneSettings, issues: &mut Vec<SkinIssue>) -> SceneSettings {
    fix_number(
        &mut scene.horizon,
        0.62,
        (0.0, 1.0),
        "scene.horizon",
        issues,
    );
    scene
}

fn tidy_layer(mut layer: Layer, path: &str, issues: &mut Vec<SkinIssue>) -> Layer {
    let at = |key: &str| join_path(path, key);
    match &mut layer {
        Layer::Sky { colors } => fix_gradient(colors, model::sky_colors(), &at("colors"), issues),
        Layer::Stars {
            density,
            twinkle,
            parallax,
        } => {
            fix_number(density, 1.0, (0.0, 10.0), &at("density"), issues);
            fix_number(twinkle, 0.45, (0.0, 1.0), &at("twinkle"), issues);
            fix_number(parallax, 0.3, (0.0, 1.0), &at("parallax"), issues);
        }
        Layer::Meteors { every_s, parallax } => {
            fix_number(every_s, 2.6, (0.1, 3600.0), &at("every_s"), issues);
            fix_number(parallax, 0.3, (0.0, 1.0), &at("parallax"), issues);
        }
        Layer::Sun { size, colors, .. } => {
            fix_number(size, 0.14, (0.01, 1.0), &at("size"), issues);
            fix_gradient(colors, model::sun_colors(), &at("colors"), issues);
        }
        Layer::Mountains { peaks, .. } => {
            for peak in peaks.iter_mut().flatten() {
                fix_number(peak, 0.0, (0.0, 1.0), &at("peaks"), issues);
            }
        }
        Layer::Grid { floor, speed, .. } => {
            fix_gradient(floor, model::floor_colors(), &at("floor"), issues);
            fix_number(speed, 1.6, (0.0, 20.0), &at("speed"), issues);
        }
        Layer::Title { chrome } => {
            fix_gradient(chrome, model::chrome_colors(), &at("chrome"), issues)
        }
        Layer::Image(image) => tidy_image(image, path, issues),
        Layer::Horizon { .. } => {}
    }
    layer
}

fn tidy_image(image: &mut ImageLayer, path: &str, issues: &mut Vec<SkinIssue>) {
    if let Scale::Factor(factor) = image.scale
        && factor > 64.0
    {
        issues.push(issue(
            &join_path(path, "scale"),
            format!("{factor} is too large, using 64"),
        ));
        image.scale = Scale::Factor(64.0);
    }
    let frames = image.frames.clamp(1, 64);
    if frames != image.frames {
        issues.push(issue(
            &join_path(path, "frames"),
            format!(
                "{} is out of range, using {frames} (allowed 1 to 64)",
                image.frames
            ),
        ));
        image.frames = frames;
    }
    fix_number(
        &mut image.fps,
        8.0,
        (1.0, 60.0),
        &join_path(path, "fps"),
        issues,
    );
    fix_number(
        &mut image.parallax,
        1.0,
        (0.0, 1.0),
        &join_path(path, "parallax"),
        issues,
    );
    for speed in &mut image.scroll {
        fix_number(
            speed,
            0.0,
            (-10000.0, 10000.0),
            &join_path(path, "scroll"),
            issues,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue_for<'a>(issues: &'a [SkinIssue], path: &str) -> &'a SkinIssue {
        issues
            .iter()
            .find(|found| found.path == path)
            .unwrap_or_else(|| panic!("no issue at {path}: {issues:?}"))
    }

    #[test]
    fn builtin_skin_parses_without_issues() {
        let (skin, issues) = parse_skin(BUILTIN_SKIN_TOML, None);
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
    fn huge_scale_factors_are_capped_with_an_issue() {
        let text = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = 1000\n";
        let (skin, issues) = parse_skin(text, None);
        issue_for(&issues, "layer[0].scale");
        let Layer::Image(image) = &skin.layers[0] else {
            panic!("expected an image layer");
        };
        assert_eq!(image.scale, Scale::Factor(64.0));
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
    fn empty_gradient_falls_back_with_issue() {
        let (skin, issues) = parse_skin(
            "[colors]\nneon = []\n[[layer]]\ntype = \"sky\"\ncolors = []\n",
            None,
        );
        assert_eq!(skin.colors.neon, Colors::default().neon);
        issue_for(&issues, "colors.neon");
        assert_eq!(skin.layers[0], builtin_skin().layers[0]);
        issue_for(&issues, "layer[0].colors");
    }

    #[test]
    fn zero_frames_is_clamped_to_one() {
        let text = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nframes = 0\n[[layer]]\ntype = \"image\"\nfile = \"b.png\"\nframes = 500\n";
        let (skin, issues) = parse_skin(text, None);
        let frames: Vec<u32> = skin
            .layers
            .iter()
            .map(|layer| match layer {
                Layer::Image(image) => image.frames,
                _ => 0,
            })
            .collect();
        assert_eq!(frames, vec![1, 64]);
        issue_for(&issues, "layer[0].frames");
        issue_for(&issues, "layer[1].frames");
    }

    #[test]
    fn not_a_number_falls_back_to_default() {
        let (skin, issues) = parse_skin("[scene]\nhorizon = nan\n", None);
        assert_eq!(skin.scene.horizon, 0.62);
        issue_for(&issues, "scene.horizon");
        let (skin, _) = parse_skin("[scene]\nhorizon = 7.0\n", None);
        assert_eq!(skin.scene.horizon, 1.0);
    }

    #[test]
    fn zero_meteor_interval_is_clamped() {
        let (skin, issues) = parse_skin("[[layer]]\ntype = \"meteors\"\nevery_s = 0\n", None);
        let Layer::Meteors { every_s, .. } = &skin.layers[0] else {
            panic!("expected a meteors layer");
        };
        assert!(*every_s > 0.0);
        issue_for(&issues, "layer[0].every_s");
    }

    #[test]
    fn negative_numbers_are_clamped() {
        let text =
            "[[layer]]\ntype = \"grid\"\nspeed = -3\n[[layer]]\ntype = \"stars\"\ndensity = -1\n";
        let (skin, issues) = parse_skin(text, None);
        assert!(matches!(skin.layers[0], Layer::Grid { speed, .. } if speed == 0.0));
        assert!(matches!(skin.layers[1], Layer::Stars { density, .. } if density == 0.0));
        issue_for(&issues, "layer[0].speed");
        issue_for(&issues, "layer[1].density");
    }

    #[test]
    fn title_chrome_and_shadow_are_skinnable() {
        let text = "[colors]\nshadow = \"#000000\"\n[[layer]]\ntype = \"title\"\nchrome = [\"#FF0000\", \"#0000FF\"]\n[[layer]]\ntype = \"title\"\nchrome = []\n";
        let (skin, issues) = parse_skin(text, None);
        assert_eq!(skin.colors.shadow, Rgb(0, 0, 0));
        assert_eq!(
            skin.layers[0],
            Layer::Title {
                chrome: vec![Rgb(255, 0, 0), Rgb(0, 0, 255)]
            }
        );
        assert_eq!(skin.layers[1], builtin_skin().layers[7]);
        issue_for(&issues, "layer[1].chrome");
        assert_eq!(Colors::default().shadow, Rgb(14, 3, 30));
    }

    #[test]
    fn invalid_toml_gives_the_default_skin_and_one_issue() {
        let (skin, issues) = parse_skin("[colors\n", None);
        assert_eq!(issues.len(), 1);
        assert_eq!(skin.layers, builtin_skin().layers);
    }
}
