use std::collections::HashSet;
use std::io::{self, Write};
use std::path::Path;

use super::image::{fit_sprite, load_sprite, load_sprite_bytes};
use super::terminal_pictures::list_terminal_picture_issues;
use super::{
    BUILTIN_LOGO_PNG, ImageLayer, Layer, Scale, Skin, SkinIssue, Sprite, Tint, find_name_clash,
    load_skin_target, resolve_skin_path,
};
use crate::color::Rgb;
use crate::scene::{has_glyph, logo_cells};
use crate::term::{ColorMode, Painter};
use crate::text::remove_control_chars;

const SCREEN_COLUMNS: usize = 200;
const SCREEN_PIXEL_ROWS: usize = 100;
const PREVIEW_COLUMNS: usize = 40;

struct CheckedImage {
    label: String,
    file: String,
    layer: Option<ImageLayer>,
    result: Result<Sprite, String>,
}

fn load_embedded_fallback(skin: &Skin, file: &str, frames: u32) -> Result<Sprite, String> {
    match (skin.is_package() && skin.logo.is_file_explicit) || file != "logo.png" {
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
    layer: Option<&ImageLayer>,
) -> CheckedImage {
    CheckedImage {
        label,
        file: file.to_string(),
        layer: layer.cloned(),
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
            Some(image),
        ));
    }
    if let Some(file) = &skin.header.image {
        images.push(check_image(skin, "header".to_string(), file, 1, None));
    }
    if let Some(file) = &skin.text.title_image {
        images.push(check_image(skin, "title".to_string(), file, 1, None));
    }
    let notifications = &skin.colors.notifications;
    if let Some(file) = &notifications.picture {
        let frames = notifications.picture_frames;
        images.push(check_image(skin, "pop-up".to_string(), file, frames, None));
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
    let layer = image.layer.as_ref()?;
    let scale = layer.scale;
    let sprite = image.result.as_ref().ok()?;
    let factor = match scale {
        Scale::Factor(factor) => factor,
        _ => 1.0,
    };
    let share_of_screen = |pixels: usize, screen: usize, scroll: f32| match scroll == 0.0 {
        true => pixels as f32 * factor / screen as f32,
        false => 0.0,
    };
    let wide = share_of_screen(sprite.w, SCREEN_COLUMNS, layer.scroll[0]);
    let tall = share_of_screen(sprite.h, SCREEN_PIXEL_ROWS, layer.scroll[1]);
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
