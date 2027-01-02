mod active;
mod base64;
mod builtin;
#[cfg(test)]
mod builtin_tests;
pub mod cache;
mod check;
#[cfg(test)]
mod check_tests;
mod commands;
mod derived;
mod drawing;
mod entry;
mod file;
#[cfg(test)]
mod file_tests;
pub mod image;
mod layer_read;
mod model;
mod notification;
mod pack;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod parse_tests;
mod read_helpers;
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
mod tidy;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use toml::{Table, Value};

pub use model::{
    Anchor, Colors, Header, ImageLayer, Layer, Logo, Scale, SceneSettings, Skin, SkinIssue, Texts,
    Tint,
};
pub use sections_model::{
    Companion, Glyphs, IntroColors, Motion, TabMarks, TerminalLook, TerminalScheme,
};

pub use active::{load_skin, try_load_skin};
pub use base64::{decode_base64, encode_base64};
pub use builtin::{
    find_builtin_skin_bytes, is_builtin_skin_name, label_skin, list_builtin_skins,
    load_builtin_skin, read_builtin_author,
};
pub use check::check_skin;
pub use commands::{check_new_skin_name, list_skins, new_skin};
pub use derived::{read_tab_marks, write_tab_marks};
pub use drawing::draw_picture;
pub use entry::SkinEntry;
pub(crate) use file::drop_layers_without_pictures;
pub use file::{
    build_skin_package, find_size_warning, load_skin_package, load_skin_package_bytes,
    read_skin_package_summary, write_package_text, write_skin_package,
};
use image::read_png_bytes;
pub use image::{ImageSet, Rgba, Sprite};
#[cfg(test)]
use layer_read::layer_keys;
use layer_read::read_layers;
pub use notification::NotificationLook;
pub(crate) use notification::load_notification_picture;
pub(crate) use pack::read_pictures;
pub use pack::{find_name_clash, load_skin_target, pack_skin, unpack_skin, use_skin};
use read_helpers::{
    closest_key, decode_table, issue, join_path, read_clean_text, read_section, report_unknown_keys,
};
use tidy::{cap_list, fix_number, tidy_colors, tidy_logo, tidy_scene};

pub use layer_read::{MAX_LAYERS, describe_layer_limit};
pub use reference::render_reference;
pub use schema::{
    Field, FieldKind, LAYER_TYPE_NAMES, MAX_LIST_ITEMS, fallback_default, list_fields,
    list_layer_fields,
};

pub const BUILTIN_SKIN_NAME: &str = "synthwave";
pub const BUILTIN_SKIN_TOML: &str = include_str!("../../skins/synthwave/skin.toml");
pub const BUILTIN_LOGO_PNG: &[u8] = include_bytes!("../../skins/synthwave/logo.png");

pub fn builtin_skin() -> Skin {
    parse_skin(BUILTIN_SKIN_TOML, None).0
}

fn read_logo(table: &Table, issues: &mut Vec<SkinIssue>) -> Logo {
    let mut logo = tidy_logo(
        read_section(table, "logo", &["file", "size", "tint", "shadow"], issues),
        issues,
    );
    logo.is_file_explicit = table
        .get("logo")
        .and_then(Value::as_table)
        .is_some_and(|section| section.contains_key("file"));
    logo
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
    let (skin, found) = read_skin_table(&table, dir);
    issues.extend(found);
    (skin, issues)
}

pub(super) fn read_skin_table(table: &Table, dir: Option<PathBuf>) -> (Skin, Vec<SkinIssue>) {
    let mut issues = Vec::new();
    report_unknown_keys(
        table,
        "",
        &[
            "name",
            "author",
            "format",
            "colors",
            "text",
            "logo",
            "header",
            "scene",
            "layer",
            "images",
            "tab",
            "companion",
            "glyphs",
            "intro",
            "outro",
            "terminal",
            "notifications",
        ],
        &mut issues,
    );
    let mut skin = Skin {
        name: read_clean_text(table, "name", "Unnamed", &mut issues),
        author: read_clean_text(table, "author", "", &mut issues),
        colors: tidy_colors(
            read_section(
                table,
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
                table,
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
        logo: read_logo(table, &mut issues),
        header: read_section(table, "header", &["image"], &mut issues),
        scene: tidy_scene(
            read_section(table, "scene", &["horizon"], &mut issues),
            &mut issues,
        ),
        layers: read_layers(table, &mut issues),
        tab: sections::read_tab(table, &mut issues),
        companion: sections::read_companion(table, &mut issues),
        glyphs: sections::read_glyphs(table, &mut issues),
        intro: sections::read_motion(
            table,
            "intro",
            Motion::default_intro(),
            sections::INTRO_KEYS,
            sections::INTRO_TEXT_KEYS,
            &mut issues,
        ),
        intro_colors: sections::read_intro_colors(table, &mut issues),
        outro: sections::read_motion(
            table,
            "outro",
            Motion::default_outro(),
            sections::MOTION_KEYS,
            sections::OUTRO_TEXT_KEYS,
            &mut issues,
        ),
        terminal: TerminalLook::default(),
        images: BTreeMap::new(),
        dir,
    };
    skin.terminal = sections::read_terminal(table, &skin.colors, &mut issues);
    skin.colors.notifications = notification::read_notifications(table, &mut issues);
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
