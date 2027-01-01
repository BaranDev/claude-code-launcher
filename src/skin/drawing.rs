use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use png::{BitDepth, ColorType, Encoder};

use super::image::{Rgba, Sprite};
use crate::color::Rgb;

const CLEAR: Rgba = Rgba(0, 0, 0, 0);
const BEHIND: Rgba = Rgba(128, 128, 128, 255);

type Palette = BTreeMap<char, Rgba>;

fn read_color(line: &str, number: usize) -> Result<(char, Rgba), String> {
    let wrong = || format!("line {number} is not a color such as `a = #FF8A3D`");
    let (letter, color) = line.split_once('=').ok_or_else(wrong)?;
    let mut letters = letter.trim().chars();
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return Err(wrong());
    };
    let Rgb(red, green, blue) = Rgb::from_hex(color.trim()).ok_or_else(wrong)?;
    Ok((letter, Rgba(red, green, blue, 255)))
}

fn read_row(row: &str, number: usize, palette: &Palette) -> Result<Vec<Rgba>, String> {
    row.chars()
        .map(|letter| match letter {
            '.' => Ok(CLEAR),
            _ => palette
                .get(&letter)
                .copied()
                .ok_or_else(|| format!("line {number} uses `{letter}`, which has no color")),
        })
        .collect()
}

pub(super) fn read_drawing(text: &str) -> Result<Sprite, String> {
    let mut lines = (1..).zip(text.lines().map(str::trim));
    let colors = lines
        .by_ref()
        .skip_while(|(_, line)| line.is_empty())
        .take_while(|(_, line)| !line.is_empty());
    let palette = colors
        .map(|(number, line)| read_color(line, number))
        .collect::<Result<Palette, String>>()?;
    let mut sprite = Sprite::default();
    let mut is_new_frame = true;
    for (number, line) in lines {
        if line.is_empty() {
            is_new_frame = true;
            continue;
        }
        let row = read_row(line, number, &palette)?;
        if sprite.frames.is_empty() {
            sprite.w = row.len();
        }
        if row.len() != sprite.w {
            return Err(format!(
                "line {number} has {} pixels, the first row has {}",
                row.len(),
                sprite.w
            ));
        }
        if std::mem::take(&mut is_new_frame) {
            sprite.frames.push(Vec::new());
        }
        sprite
            .frames
            .last_mut()
            .into_iter()
            .for_each(|frame| frame.extend(&row));
    }
    let Some(first) = sprite.frames.first() else {
        return Err("there are no pixel rows after the colors and an empty line".to_string());
    };
    sprite.h = first.len() / sprite.w;
    match sprite
        .frames
        .iter()
        .find(|frame| frame.len() != first.len())
    {
        Some(other) => Err(format!(
            "every frame needs the same height, one has {} rows and another {}",
            sprite.h,
            other.len() / sprite.w
        )),
        None => Ok(sprite),
    }
}

pub(super) fn encode_drawing(sprite: &Sprite, zoom: usize) -> Result<Vec<u8>, String> {
    let is_copy_to_look_at = zoom > 1;
    let paint = |pixel: Rgba| match pixel {
        CLEAR if is_copy_to_look_at => BEHIND,
        _ => pixel,
    };
    let width = sprite.w * sprite.frames.len();
    let pixels: Vec<u8> = (0..sprite.h * zoom)
        .flat_map(|y| (0..width * zoom).map(move |x| (x / zoom, y / zoom)))
        .map(|(x, y)| paint(sprite.frames[x / sprite.w][y * sprite.w + x % sprite.w]))
        .flat_map(|Rgba(red, green, blue, alpha)| [red, green, blue, alpha])
        .collect();
    let describe = |error: png::EncodingError| format!("could not make the PNG, {error}");
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, (width * zoom) as u32, (sprite.h * zoom) as u32);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(describe)?;
    writer.write_image_data(&pixels).map_err(describe)?;
    writer.finish().map_err(describe)?;
    Ok(bytes)
}

pub fn draw_picture(file: &Path, should_overwrite: bool) -> Result<String, String> {
    let text = fs::read_to_string(file)
        .map_err(|error| format!("could not read {}, {error}", file.display()))?;
    let sprite = read_drawing(&text)?;
    let (width, count) = (sprite.w * sprite.frames.len(), sprite.frames.len());
    if width > 256 || sprite.h > 256 || count > 64 {
        return Err(format!(
            "the drawing is {width}x{} pixels with {count} frames, at most 256x256 and 64 frames fit",
            sprite.h
        ));
    }
    let picture = file.with_extension("png");
    let copy = file.with_extension("big.png");
    for (target, zoom) in [(&picture, 1), (&copy, (1200 / width).clamp(2, 24))] {
        if target.exists() && !should_overwrite {
            return Err(format!(
                "{} already exists. Add --force to replace it",
                target.display()
            ));
        }
        fs::write(target, encode_drawing(&sprite, zoom)?)
            .map_err(|error| format!("could not write {}, {error}", target.display()))?;
    }
    Ok(format!(
        "Drew {} with {count} frames of {}x{} pixels. Look at it in {}",
        picture.display(),
        sprite.w,
        sprite.h,
        copy.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::image::load_sprite_bytes;

    const BLINK: &str = "k = #102030\np = #FF8FB8\n\n.kk.\nkppk\n\n.kk.\nkkkk\n";

    #[test]
    fn letters_become_the_same_pixels_in_a_picture() {
        let sprite = read_drawing(BLINK).unwrap();
        assert_eq!((sprite.w, sprite.h, sprite.frames.len()), (4, 2, 2));
        let bytes = encode_drawing(&sprite, 1).unwrap();
        assert_eq!(load_sprite_bytes("blink.png", &bytes, 2).unwrap(), sprite);
        let large = encode_drawing(&sprite, 3).unwrap();
        let large = load_sprite_bytes("blink.big.png", &large, 1).unwrap();
        assert_eq!((large.w, large.h), (24, 6));
        assert_eq!(large.frames[0][0], BEHIND);
    }

    #[test]
    fn mistakes_name_the_line() {
        let table = [
            ("k #102030\n\nk\n", "line 1 is not a color"),
            ("k = #102030\n\nkk\nkkk\n", "line 4 has 3 pixels"),
            ("k = #102030\n\nkx\n", "line 3 uses `x`"),
            ("k = #102030\n", "no pixel rows"),
            ("k = #102030\n\nk\nk\n\nk\n", "same height"),
        ];
        for (text, expected) in table {
            let problem = read_drawing(text).unwrap_err();
            assert!(problem.contains(expected), "{problem}");
        }
    }

    #[test]
    fn a_picture_that_is_there_is_only_replaced_when_asked() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("blink.txt");
        fs::write(&file, BLINK).unwrap();
        draw_picture(&file, false).unwrap();
        assert!(folder.path().join("blink.big.png").is_file());
        assert!(draw_picture(&file, false).unwrap_err().contains("--force"));
        draw_picture(&file, true).unwrap();
        fs::write(&file, format!("k = #102030\n\n{}\n", "k".repeat(257))).unwrap();
        assert!(draw_picture(&file, true).unwrap_err().contains("256x256"));
    }
}
