use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::image::{fit_sprite, load_sprite, load_sprite_bytes};
use super::terminal_pictures::list_terminal_picture_issues;
use super::{
    BUILTIN_LOGO_PNG, BUILTIN_SKIN_TOML, Layer, Scale, Skin, SkinEntry, SkinIssue, Sprite, Tint,
    find_name_clash, is_builtin_skin_name, list_builtin_skins, load_skin_target,
    read_builtin_author, read_skin_package_summary, resolve_skin_path, try_load_skin,
    write_skin_package,
};
use crate::color::Rgb;
use crate::scene::{has_glyph, logo_cells};
use crate::term::{ColorMode, Painter};
use crate::text::remove_control_chars;

const MAX_NAME_LENGTH: usize = 40;
const SCREEN_COLUMNS: usize = 200;
const SCREEN_PIXEL_ROWS: usize = 100;
const PREVIEW_COLUMNS: usize = 40;

struct CheckedImage {
    label: String,
    file: String,
    scale: Option<Scale>,
    result: Result<Sprite, String>,
}

fn build_entry(name: &str, launcher_dir: &Path) -> SkinEntry {
    let package = launcher_dir.join("skins").join(format!("{name}.cclskin"));
    let loaded = match package.is_file() {
        true => read_skin_package_summary(&package),
        false => try_load_skin(name, launcher_dir),
    };
    match loaded {
        Ok((skin, issues)) => SkinEntry {
            name: name.to_string(),
            author: skin.author,
            builtin: false,
            issues,
        },
        Err(issue) => SkinEntry {
            name: name.to_string(),
            author: String::new(),
            builtin: false,
            issues: vec![issue],
        },
    }
}

fn find_skin_names(launcher_dir: &Path) -> Vec<String> {
    let Ok(listing) = fs::read_dir(launcher_dir.join("skins")) else {
        return Vec::new();
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    for found in listing.flatten() {
        let path = found.path();
        let is_package = path.is_file() && path.extension().is_some_and(|ext| ext == "cclskin");
        let name = match (is_package, path.join("skin.toml").is_file()) {
            (true, _) => path.file_stem(),
            (false, true) => path.file_name(),
            (false, false) => None,
        };
        names.extend(name.and_then(|name| name.to_str()).map(str::to_string));
    }
    names.into_iter().take(200).collect()
}

fn build_builtin_entry(name: &str, folder_names: &[String], launcher_dir: &Path) -> SkinEntry {
    if folder_names.iter().any(|folder_name| folder_name == name) {
        return build_entry(name, launcher_dir);
    }
    SkinEntry {
        name: name.to_string(),
        author: read_builtin_author(name),
        builtin: true,
        issues: Vec::new(),
    }
}

pub fn list_skins(launcher_dir: &Path) -> Vec<SkinEntry> {
    let names = find_skin_names(launcher_dir);
    let builtin_entries = list_builtin_skins()
        .iter()
        .map(|(name, _)| build_builtin_entry(name, &names, launcher_dir));
    let folder_entries = names
        .iter()
        .filter(|name| !is_builtin_skin_name(name))
        .map(|name| build_entry(name, launcher_dir));
    builtin_entries.chain(folder_entries).collect()
}

pub(super) fn is_valid_new_name(name: &str) -> bool {
    let is_allowed = |glyph: char| glyph.is_ascii_alphanumeric() || glyph == '-' || glyph == '_';
    (1..=MAX_NAME_LENGTH).contains(&name.chars().count())
        && name.chars().all(is_allowed)
        && !is_device_name(name)
}

fn is_device_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let numbered = |prefix: &str| {
        lower
            .strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
    };
    matches!(lower.as_str(), "con" | "nul" | "aux" | "prn") || numbered("com") || numbered("lpt")
}

pub fn new_skin(name: &str, launcher_dir: &Path) -> Result<PathBuf, String> {
    if !is_valid_new_name(name) {
        return Err(format!(
            "`{name}` is not a valid skin name. Use 1 to {MAX_NAME_LENGTH} letters, digits, - or _."
        ));
    }
    let skins_dir = launcher_dir.join("skins");
    let package = skins_dir.join(format!("{name}.cclskin"));
    let folder = skins_dir.join(name);
    if folder.exists() || package.exists() {
        return Err(format!("{} already exists", package.display()));
    }
    fs::create_dir_all(&skins_dir)
        .map_err(|error| format!("could not create {}: {error}", package.display()))?;
    let images = BTreeMap::from([("logo.png".to_string(), BUILTIN_LOGO_PNG.to_vec())]);
    write_skin_package(&package, BUILTIN_SKIN_TOML, &images)?;
    Ok(package)
}

fn load_embedded_fallback(skin: &Skin, file: &str, frames: u32) -> Result<Sprite, String> {
    match skin.is_package() || file != "logo.png" {
        true => Err(format!("`{file}` is not in [images]")),
        false => load_sprite_bytes("logo.png", BUILTIN_LOGO_PNG, frames),
    }
}

fn load_image(skin: &Skin, file: &str, frames: u32) -> Result<Sprite, String> {
    if let Some(bytes) = skin.images.get(file) {
        return load_sprite_bytes(file, bytes, frames);
    }
    let Some(dir) = skin.dir.as_deref() else {
        return load_embedded_fallback(skin, file, frames);
    };
    let path = resolve_skin_path(dir, file)?;
    load_sprite(&path, frames)
}

fn check_image(
    skin: &Skin,
    label: String,
    file: &str,
    frames: u32,
    scale: Option<Scale>,
) -> CheckedImage {
    CheckedImage {
        label,
        file: file.to_string(),
        scale,
        result: load_image(skin, file, frames),
    }
}

fn collect_images(skin: &Skin) -> Vec<CheckedImage> {
    let mut images = Vec::new();
    if let Some(file) = &skin.logo.file {
        images.push(check_image(skin, "logo".to_string(), file, 1, None));
    }
    let layer_images = skin
        .layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| match layer {
            Layer::Image(image) => Some((index + 1, image)),
            _ => None,
        });
    for (number, image) in layer_images {
        let label = format!("layer {number}");
        images.push(check_image(
            skin,
            label,
            &image.file,
            image.frames,
            Some(image.scale),
        ));
    }
    if let Some(file) = &skin.header.image {
        images.push(check_image(skin, "header".to_string(), file, 1, None));
    }
    if let Some(file) = &skin.text.title_image {
        images.push(check_image(skin, "title".to_string(), file, 1, None));
    }
    images
}

fn count_colors(sprite: &Sprite) -> usize {
    sprite
        .frames
        .iter()
        .flatten()
        .filter(|pixel| pixel.3 > 0)
        .map(|pixel| (pixel.0, pixel.1, pixel.2))
        .collect::<HashSet<_>>()
        .len()
}

fn pluralize(count: usize, word: &str) -> String {
    match count {
        1 => format!("{count} {word}"),
        _ => format!("{count} {word}s"),
    }
}

fn describe_image(image: &CheckedImage) -> String {
    match &image.result {
        Ok(sprite) => format!(
            "{} ({}): {}x{} pixels, {}, {}",
            image.label,
            image.file,
            sprite.w,
            sprite.h,
            pluralize(sprite.frames.len(), "frame"),
            pluralize(count_colors(sprite), "color"),
        ),
        Err(message) => format!(
            "{} ({}): {message} {}",
            image.label,
            image.file,
            describe_fallback(image)
        ),
    }
}

fn describe_fallback(image: &CheckedImage) -> &'static str {
    match image.label == "logo" {
        true => "The built-in logo is used instead.",
        false => "It will be skipped.",
    }
}

fn warn_about_size(image: &CheckedImage) -> Option<String> {
    let scale = image.scale?;
    let sprite = image.result.as_ref().ok()?;
    let factor = match scale {
        Scale::Factor(factor) => factor,
        _ => 1.0,
    };
    let wide = sprite.w as f32 * factor / SCREEN_COLUMNS as f32;
    let tall = sprite.h as f32 * factor / SCREEN_PIXEL_ROWS as f32;
    let ratio = wide.max(tall);
    let name = &image.file;
    match scale {
        Scale::Fit | Scale::Fill if ratio >= 2.0 => Some(format!(
            "{name} is {ratio:.0}x larger than the screen, fine detail will be lost. A smaller image looks sharper."
        )),
        Scale::Pixel | Scale::Factor(_) if ratio > 1.0 => Some(format!(
            "{name} is {}x{} pixels, larger than the screen ({SCREEN_COLUMNS}x{SCREEN_PIXEL_ROWS} pixels at 200x50 cells), so its edges will be cut off. Use scale = \"fit\" or a smaller image.",
            sprite.w, sprite.h
        )),
        _ => None,
    }
}

fn warn_about_title(skin: &Skin) -> Option<String> {
    let mut missing: Vec<char> = skin
        .text
        .title_joined()
        .chars()
        .filter(|glyph| !has_glyph(*glyph))
        .collect();
    missing.sort();
    missing.dedup();
    if missing.is_empty() {
        return None;
    }
    let listed: Vec<String> = missing.iter().map(|glyph| format!("`{glyph}`")).collect();
    Some(format!(
        "The title has characters the 5x7 font does not have, so they draw as blanks: {}. Use letters, digits, space or . , ! ? - : '",
        listed.join(" ")
    ))
}

fn shrink_for_preview(sprite: &Sprite, columns: usize) -> Sprite {
    match sprite.w <= columns {
        true => sprite.clone(),
        false => fit_sprite(sprite, Scale::Fit, columns, 4096),
    }
}

fn pick_previews(skin: &Skin, images: &[CheckedImage]) -> Vec<(Sprite, Vec<Rgb>)> {
    let tint = match skin.logo.tint {
        Tint::Neon => skin.colors.neon.clone(),
        Tint::None => Vec::new(),
    };
    let logo_columns = usize::from(skin.logo.size).clamp(1, PREVIEW_COLUMNS);
    let logo = images
        .iter()
        .find(|image| image.label == "logo")
        .and_then(|image| image.result.as_ref().ok())
        .map(|sprite| (shrink_for_preview(sprite, logo_columns), tint));
    let first_layer = images
        .iter()
        .find(|image| image.label.starts_with("layer"))
        .and_then(|image| image.result.as_ref().ok())
        .map(|sprite| (shrink_for_preview(sprite, PREVIEW_COLUMNS), Vec::new()));
    logo.into_iter().chain(first_layer).collect()
}

fn write_previews(skin: &Skin, images: &[CheckedImage], out: &mut impl Write) -> io::Result<()> {
    let previews = pick_previews(skin, images);
    if previews.is_empty() {
        return Ok(());
    }
    let modes = [
        (ColorMode::TrueColor, "truecolor"),
        (ColorMode::Palette256, "256 colors"),
        (ColorMode::Palette16, "16 colors"),
    ];
    for (mode, label) in modes {
        writeln!(out, "\nPreview in {label}:")?;
        let painter = Painter::new(mode, true);
        for (sprite, tint) in &previews {
            for row in logo_cells(sprite, tint, skin.colors.background, &painter) {
                writeln!(out, "  {row}")?;
            }
        }
    }
    Ok(())
}

fn write_safe_line(out: &mut impl Write, line: &str) -> io::Result<()> {
    writeln!(out, "{}", remove_control_chars(line))
}

fn write_report(
    name: &str,
    skin: &Skin,
    issues: &[SkinIssue],
    out: &mut impl Write,
) -> io::Result<()> {
    let images = collect_images(skin);
    write_safe_line(out, &format!("Skin `{name}`: {} loaded.", skin.name))?;
    if !skin.author.is_empty() {
        write_safe_line(out, &format!("Author: {}", skin.author))?;
    }
    match &skin.dir {
        Some(dir) => write_safe_line(out, &format!("Folder: {}", dir.display()))?,
        None => writeln!(out, "Built into the launcher.")?,
    }
    writeln!(out, "\nImages:")?;
    for image in &images {
        write_safe_line(out, &format!("  {}", describe_image(image)))?;
    }
    if images.is_empty() {
        writeln!(out, "  none")?;
    }
    write_previews(skin, &images, out)?;
    let mut notes: Vec<String> = issues.iter().map(ToString::to_string).collect();
    notes.extend(images.iter().filter_map(warn_about_size));
    notes.extend(warn_about_title(skin));
    match notes.is_empty() {
        true => writeln!(out, "\nNo problems found.")?,
        false => writeln!(out, "\nThings to fix:")?,
    }
    for note in &notes {
        write_safe_line(out, &format!("  - {note}"))?;
    }
    Ok(())
}

pub fn check_skin(name: &str, launcher_dir: &Path, out: &mut impl Write) -> i32 {
    let (written, exit_code) = match load_skin_target(name, launcher_dir) {
        Ok((skin, mut issues)) => {
            issues.extend(find_name_clash(name, launcher_dir));
            issues.extend(list_terminal_picture_issues(&skin));
            (write_report(name, &skin, &issues, out), 0)
        }
        Err(issue) => (
            write_safe_line(out, &format!("Skin `{name}` cannot be loaded. {issue}")),
            1,
        ),
    };
    match written {
        Ok(()) => exit_code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::skin::test_png::encode_solid;
    use crate::skin::{builtin_skin, load_skin, load_skin_package};

    fn write_skin(launcher: &Path, name: &str, text: &str) -> std::path::PathBuf {
        let folder = launcher.join("skins").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("skin.toml"), text).unwrap();
        folder
    }

    fn run_check(name: &str, launcher: &Path) -> (i32, String) {
        let mut out = Vec::new();
        let code = check_skin(name, launcher, &mut out);
        (code, String::from_utf8(out).unwrap())
    }

    const IMAGE_LAYER: &str = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\n";

    #[test]
    fn new_skin_writes_the_default_as_a_file() {
        let launcher = tempfile::tempdir().unwrap();
        let package = new_skin("mine", launcher.path()).unwrap();
        assert_eq!(package, launcher.path().join("skins").join("mine.cclskin"));
        let (skin, issues) = load_skin_package(&package).unwrap();
        assert!(issues.is_empty(), "{issues:?}");
        assert!(skin.images.contains_key("logo.png"));
    }

    #[test]
    fn new_skin_refuses_existing_and_bad_names() {
        let launcher = tempfile::tempdir().unwrap();
        assert!(new_skin("mine", launcher.path()).is_ok());
        assert!(new_skin("mine", launcher.path()).is_err());
        for name in [
            "../x",
            "a/b",
            "a\\b",
            "",
            "has space",
            "dot.dot",
            &"n".repeat(41),
        ] {
            assert!(new_skin(name, launcher.path()).is_err(), "{name}");
        }
        assert!(new_skin("ok_name-2", launcher.path()).is_ok());
    }

    #[test]
    fn check_names_a_missing_image_and_still_loads() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "gappy", IMAGE_LAYER);
        let (code, text) = run_check("gappy", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("ship.png"), "{text}");
    }

    #[test]
    fn check_exits_nonzero_when_the_skin_cannot_load() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "broken", "name = [");
        let (code, text) = run_check("broken", launcher.path());
        assert_eq!(code, 1);
        assert!(text.contains("not valid TOML"), "{text}");
        let (code, text) = run_check("nope", launcher.path());
        assert_eq!(code, 1);
        assert!(text.contains("nope"), "{text}");
    }

    #[test]
    fn check_warns_on_big_image() {
        let launcher = tempfile::tempdir().unwrap();
        let folder = write_skin(launcher.path(), "big", IMAGE_LAYER);
        fs::write(
            folder.join("ship.png"),
            encode_solid(600, 300, [9, 9, 9, 255]),
        )
        .unwrap();
        let (code, text) = run_check("big", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("ship.png"), "{text}");
        assert!(text.contains("600x300"), "{text}");
        assert!(text.contains("larger than the screen"), "{text}");
    }

    #[test]
    fn check_reports_sizes_colors_and_three_previews() {
        let launcher = tempfile::tempdir().unwrap();
        let (code, text) = run_check("synthwave", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("logo.png"), "{text}");
        for mode in ["truecolor", "256 colors", "16 colors"] {
            assert!(text.contains(mode), "{mode}: {text}");
        }
        assert!(text.contains("\x1b["), "{text}");
        assert!(!text.contains("larger than the screen"), "{text}");
    }

    #[test]
    fn check_counts_frames_and_colors() {
        let launcher = tempfile::tempdir().unwrap();
        let layer = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\nframes = 2\n";
        let folder = write_skin(launcher.path(), "anim", layer);
        fs::write(folder.join("ship.png"), encode_solid(8, 4, [1, 2, 3, 255])).unwrap();
        let (_, text) = run_check("anim", launcher.path());
        assert!(text.contains("4x4"), "{text}");
        assert!(text.contains("2 frames"), "{text}");
        assert!(text.contains("1 color"), "{text}");
    }

    #[test]
    fn folder_overrides_builtin() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "synthwave", "[text]\nbrand = \"X\"");
        let (skin, issues) = load_skin("synthwave", launcher.path());
        assert_eq!(skin.text.brand, "X");
        assert!(issues.is_empty());
    }

    #[test]
    fn list_puts_builtin_first_then_sorted_folders() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "zeta", "author = \"Z\"");
        write_skin(launcher.path(), "alpha", "");
        fs::create_dir_all(launcher.path().join("skins").join("no-toml")).unwrap();
        let entries = list_skins(launcher.path());
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["synthwave", "bubblegum", "voyage", "alpha", "zeta"]);
        assert!(entries[0].builtin);
        assert_eq!(entries[0].author, builtin_skin().author);
        assert_eq!(entries[4].author, "Z");
        assert!(!entries[4].builtin);
    }

    #[test]
    fn list_shows_an_overriding_folder_once() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "synthwave", "author = \"Me\"");
        let entries = list_skins(launcher.path());
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "synthwave");
        assert_eq!(entries[0].author, "Me");
        assert!(!entries[0].builtin);
    }

    #[test]
    fn list_keeps_broken_skins_with_their_issues() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "broken", "name = [");
        let entries = list_skins(launcher.path());
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[3].name, "broken");
        assert!(entries[3].issues[0].message.contains("not valid TOML"));
    }

    #[test]
    fn list_scans_at_most_200_folders() {
        let launcher = tempfile::tempdir().unwrap();
        for index in 0..210 {
            write_skin(launcher.path(), &format!("s{index:03}"), "");
        }
        assert_eq!(list_skins(launcher.path()).len(), 203);
    }

    #[test]
    fn check_warns_about_title_characters_without_a_glyph() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "odd", "[text]\ntitle = \"Hi @ there #\"");
        let (code, text) = run_check("odd", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("draw as blanks"), "{text}");
        assert!(text.contains('@') && text.contains('#'), "{text}");
        let (_, clean) = run_check("synthwave", launcher.path());
        assert!(!clean.contains("draw as blanks"), "{clean}");
    }

    #[test]
    fn check_says_a_bad_logo_falls_back_to_the_builtin_logo() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "nologo", "[logo]\nfile = \"gone.png\"");
        let (code, text) = run_check("nologo", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("built-in logo"), "{text}");
        assert!(!text.contains("will be skipped"), "{text}");
    }

    #[test]
    fn new_skin_refuses_windows_device_names() {
        let launcher = tempfile::tempdir().unwrap();
        for name in ["con", "NUL", "Aux", "prn", "com1", "COM9", "lpt1", "Lpt9"] {
            assert!(new_skin(name, launcher.path()).is_err(), "{name}");
        }
        assert!(new_skin("com10", launcher.path()).is_ok());
        assert!(new_skin("console", launcher.path()).is_ok());
    }

    #[test]
    fn list_filters_before_it_truncates() {
        let launcher = tempfile::tempdir().unwrap();
        for index in 0..5 {
            fs::create_dir_all(
                launcher
                    .path()
                    .join("skins")
                    .join(format!("a-stray{index}")),
            )
            .unwrap();
        }
        for index in 0..205 {
            write_skin(launcher.path(), &format!("s{index:03}"), "");
        }
        let entries = list_skins(launcher.path());
        assert_eq!(entries.len(), 203);
        assert_eq!(entries[3].name, "s000");
        assert_eq!(entries[202].name, "s199");
    }

    #[test]
    fn check_reports_unusable_terminal_pictures() {
        let launcher = tempfile::tempdir().unwrap();
        let folder = write_skin(
            launcher.path(),
            "term",
            "[terminal]\nicon = \"icon.png\"\nbackground = \"bg.png\"\n",
        );
        fs::write(folder.join("icon.png"), "just words").unwrap();
        fs::write(folder.join("bg.png"), encode_solid(2, 2, [1, 2, 3, 255])).unwrap();
        let (code, text) = run_check("term", launcher.path());
        assert_eq!(code, 0);
        assert!(text.contains("terminal.icon is not a PNG file"), "{text}");
        assert!(!text.contains("terminal.background"), "{text}");
    }
}
