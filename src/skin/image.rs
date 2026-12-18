use std::fs;
use std::io::Cursor;
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

use super::cache::{cache_key, fnv1a, read_cached, write_cached};
use super::{Layer, Scale, Skin, SkinIssue, resolve_skin_path};
use crate::color::{ANSI16, Rgb, ansi16, palette_entry, xterm256};
use crate::term::ColorMode;

const MAX_DIMENSION: usize = 2048;
const MAX_FRAMES: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub frames: Vec<Vec<Rgba>>,
}

#[derive(Clone, Debug, Default)]
pub struct ImageSet {
    pub layers: Vec<Option<Sprite>>,
    pub logo: Option<Sprite>,
    pub header: Option<Sprite>,
    pub title: Option<Sprite>,
}

fn read_file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn read_png_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let name = read_file_name(path);
    let unreadable = |error: std::io::Error| format!("{name} could not be read: {error}");
    let size = fs::metadata(path).map_err(unreadable)?.len();
    if size > 8 * 1024 * 1024 {
        return Err(format!(
            "{name} is {:.1} MB, the limit is 8 MB. Make it smaller in your editor.",
            size as f64 / (1024.0 * 1024.0)
        ));
    }
    fs::read(path).map_err(unreadable)
}

fn explain_png_error(name: &str, error: png::DecodingError) -> String {
    format!("{name} is not a PNG file the launcher can read ({error})")
}

fn read_png_size(name: &str, bytes: &[u8]) -> Result<(usize, usize), String> {
    let reader = Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|error| explain_png_error(name, error))?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(format!(
            "{name} is {w}x{h}, the limit is {MAX_DIMENSION}x{MAX_DIMENSION}. Resize it in your editor."
        ));
    }
    Ok((w, h))
}

fn check_frames(name: &str, w: usize, frames: u32) -> Result<(), String> {
    if frames == 0 {
        return Err(format!("{name} needs at least 1 frame"));
    }
    if frames > MAX_FRAMES {
        return Err(format!(
            "{name} asks for {frames} frames, the limit is {MAX_FRAMES} frames per image."
        ));
    }
    if !w.is_multiple_of(frames as usize) {
        return Err(format!(
            "{name} is {w} pixels wide, which cannot be split into {frames} frames. Make the width a multiple of {frames}."
        ));
    }
    Ok(())
}

fn expand_to_rgba(data: &[u8], color: ColorType) -> Option<Vec<Rgba>> {
    match color {
        ColorType::Rgba => Some(
            data.as_chunks::<4>()
                .0
                .iter()
                .map(|p| Rgba(p[0], p[1], p[2], p[3]))
                .collect(),
        ),
        ColorType::Rgb => Some(
            data.as_chunks::<3>()
                .0
                .iter()
                .map(|p| Rgba(p[0], p[1], p[2], 255))
                .collect(),
        ),
        ColorType::GrayscaleAlpha => Some(
            data.as_chunks::<2>()
                .0
                .iter()
                .map(|p| Rgba(p[0], p[0], p[0], p[1]))
                .collect(),
        ),
        ColorType::Grayscale => Some(data.iter().map(|g| Rgba(*g, *g, *g, 255)).collect()),
        ColorType::Indexed => None,
    }
}

fn decode_pixels(name: &str, bytes: &[u8]) -> Result<Vec<Rgba>, String> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|error| explain_png_error(name, error))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{name} is too large to decode"))?;
    let mut buffer = vec![0; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| explain_png_error(name, error))?;
    let (color, _) = reader.output_color_type();
    expand_to_rgba(&buffer[..info.buffer_size()], color)
        .ok_or_else(|| format!("{name} uses a PNG color layout the launcher cannot read"))
}

fn decode_sprite(
    name: &str,
    bytes: &[u8],
    w: usize,
    h: usize,
    frames: u32,
) -> Result<Sprite, String> {
    let pixels = decode_pixels(name, bytes)?;
    if pixels.len() != w * h {
        return Err(format!("{name} has damaged image data"));
    }
    let frame_w = w / frames as usize;
    let split = (0..frames as usize)
        .map(|frame| {
            (0..h)
                .flat_map(|y| {
                    let start = y * w + frame * frame_w;
                    pixels[start..start + frame_w].iter().copied()
                })
                .collect()
        })
        .collect();
    Ok(Sprite {
        w: frame_w,
        h,
        frames: split,
    })
}

pub fn load_sprite(path: &Path, frames: u32) -> Result<Sprite, String> {
    let name = read_file_name(path);
    let bytes = read_png_bytes(path)?;
    let (w, h) = read_png_size(&name, &bytes)?;
    check_frames(&name, w, frames)?;
    decode_sprite(&name, &bytes, w, h, frames)
}

fn resize_sprite(sprite: &Sprite, new_w: usize, new_h: usize) -> Sprite {
    let new_w = new_w.clamp(1, MAX_DIMENSION);
    let new_h = new_h.clamp(1, MAX_DIMENSION);
    let frames = sprite
        .frames
        .iter()
        .map(|frame| {
            (0..new_h)
                .flat_map(|y| {
                    let source_row = y * sprite.h / new_h * sprite.w;
                    (0..new_w).map(move |x| frame[source_row + x * sprite.w / new_w])
                })
                .collect()
        })
        .collect();
    Sprite {
        w: new_w,
        h: new_h,
        frames,
    }
}

fn crop_centered(sprite: &Sprite, box_w: usize, box_h: usize) -> Sprite {
    let w = sprite.w.min(box_w);
    let h = sprite.h.min(box_h);
    let left = (sprite.w - w) / 2;
    let top = (sprite.h - h) / 2;
    let frames = sprite
        .frames
        .iter()
        .map(|frame| {
            (top..top + h)
                .flat_map(|y| {
                    let start = y * sprite.w + left;
                    frame[start..start + w].iter().copied()
                })
                .collect()
        })
        .collect();
    Sprite { w, h, frames }
}

fn contain_sprite(sprite: &Sprite, box_w: usize, box_h: usize) -> Sprite {
    let (w, h) = (sprite.w, sprite.h);
    match box_w * h <= box_h * w {
        true => resize_sprite(sprite, box_w, h * box_w / w),
        false => resize_sprite(sprite, w * box_h / h, box_h),
    }
}

fn cover_sprite(sprite: &Sprite, box_w: usize, box_h: usize) -> Sprite {
    let (w, h) = (sprite.w, sprite.h);
    let covered = match box_w * h <= box_h * w {
        true => resize_sprite(sprite, (w * box_h).div_ceil(h), box_h),
        false => resize_sprite(sprite, box_w, (h * box_w).div_ceil(w)),
    };
    crop_centered(&covered, box_w, box_h)
}

pub fn fit_sprite(sprite: &Sprite, scale: Scale, box_w: usize, box_h: usize) -> Sprite {
    if sprite.w == 0 || sprite.h == 0 {
        return sprite.clone();
    }
    let (box_w, box_h) = (box_w.max(1), box_h.max(1));
    match scale {
        Scale::Pixel => sprite.clone(),
        Scale::Factor(factor) => resize_sprite(
            sprite,
            (sprite.w as f32 * factor).round() as usize,
            (sprite.h as f32 * factor).round() as usize,
        ),
        Scale::Fit => contain_sprite(sprite, box_w, box_h),
        Scale::Fill => cover_sprite(sprite, box_w, box_h),
    }
}

fn shrink_to_fit(sprite: Sprite, box_w: usize, box_h: usize) -> Sprite {
    if sprite.w <= box_w && sprite.h <= box_h {
        return sprite;
    }
    fit_sprite(&sprite, Scale::Fit, box_w, box_h)
}

fn snap_color(color: Rgb, mode: ColorMode) -> Rgb {
    match mode {
        ColorMode::TrueColor => color,
        ColorMode::Palette256 => palette_entry(xterm256(color)),
        ColorMode::Palette16 => ANSI16[usize::from(ansi16(color))],
    }
}

pub fn quantize_sprite(sprite: &Sprite, mode: ColorMode) -> Sprite {
    if mode == ColorMode::TrueColor {
        return sprite.clone();
    }
    let frames = sprite
        .frames
        .iter()
        .map(|frame| {
            frame
                .iter()
                .map(|pixel| {
                    let Rgb(r, g, b) = snap_color(Rgb(pixel.0, pixel.1, pixel.2), mode);
                    Rgba(r, g, b, pixel.3)
                })
                .collect()
        })
        .collect();
    Sprite {
        w: sprite.w,
        h: sprite.h,
        frames,
    }
}

fn reduce_logo(logo: Sprite, size: usize) -> Sprite {
    let mut reduced = shrink_to_fit(logo, size, size);
    for pixel in reduced.frames.iter_mut().flatten() {
        pixel.3 = if pixel.3 >= 100 { 255 } else { 0 };
    }
    reduced
}

fn arrange_layer(
    sprite: Sprite,
    scale: Scale,
    should_shrink_pixels: bool,
    box_w: usize,
    box_h: usize,
) -> Sprite {
    match (scale, should_shrink_pixels) {
        (Scale::Pixel, true) => shrink_to_fit(sprite, box_w, box_h),
        _ => fit_sprite(&sprite, scale, box_w, box_h),
    }
}

struct Importer<'a> {
    dir: Option<&'a Path>,
    mode: ColorMode,
    box_w: usize,
    box_h: usize,
    cache_dir: &'a Path,
    bytes_left: u64,
    issues: Vec<SkinIssue>,
}

impl Importer<'_> {
    fn report(&mut self, path: &str, message: String) {
        self.issues.push(SkinIssue {
            path: path.to_string(),
            message,
        });
    }

    fn record(&mut self, path: &str, result: Result<Sprite, String>) -> Option<Sprite> {
        match result {
            Ok(sprite) => Some(sprite),
            Err(message) => {
                self.report(path, message);
                None
            }
        }
    }

    fn spend_decoded_bytes(&mut self, name: &str, w: usize, h: usize) -> Result<(), String> {
        let needed = (w * h * 4) as u64;
        if needed > self.bytes_left {
            return Err(format!(
                "{name} would take this skin past 64 MB of decoded pixels. Use fewer or smaller images."
            ));
        }
        self.bytes_left -= needed;
        Ok(())
    }

    fn convert_bytes(
        &mut self,
        name: &str,
        bytes: &[u8],
        frames: u32,
        variant: &str,
        convert: impl FnOnce(Sprite) -> Sprite,
    ) -> Result<Sprite, String> {
        let (w, h) = read_png_size(name, bytes)?;
        check_frames(name, w, frames)?;
        self.spend_decoded_bytes(name, w, h)?;
        let base = cache_key(bytes, self.box_w, self.box_h, self.mode);
        let key = format!(
            "{base}-{:x}",
            fnv1a(format!("{variant}|{frames}").as_bytes())
        );
        if let Some(hit) = read_cached(self.cache_dir, &key) {
            return Ok(hit);
        }
        let sprite = convert(decode_sprite(name, bytes, w, h, frames)?);
        write_cached(self.cache_dir, &key, &sprite);
        Ok(sprite)
    }

    fn convert_file(
        &mut self,
        file: &str,
        frames: u32,
        variant: &str,
        convert: impl FnOnce(Sprite) -> Sprite,
    ) -> Result<Sprite, String> {
        let dir = self
            .dir
            .ok_or_else(|| format!("`{file}` cannot load because this skin has no folder"))?;
        let path = resolve_skin_path(dir, file)?;
        let bytes = read_png_bytes(&path)?;
        self.convert_bytes(&read_file_name(&path), &bytes, frames, variant, convert)
    }

    fn import_layer(&mut self, index: usize, layer: &Layer, is_header: bool) -> Option<Sprite> {
        let Layer::Image(image) = layer else {
            return None;
        };
        let (scale, mode) = (image.scale, self.mode);
        let (box_w, box_h) = (self.box_w, self.box_h);
        let variant = format!("layer:{scale:?}:{is_header}");
        let result = self.convert_file(&image.file, image.frames, &variant, move |sprite| {
            quantize_sprite(&arrange_layer(sprite, scale, is_header, box_w, box_h), mode)
        });
        self.record(&format!("layer[{index}].file"), result)
    }

    fn import_logo(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.logo.file.as_deref()?;
        let size = usize::from(skin.logo.size);
        let variant = format!("logo:{size}");
        let reduce = move |sprite| reduce_logo(sprite, size);
        let embedded: &[u8] = include_bytes!("../../skins/synthwave/logo.png");
        if self.dir.is_none() {
            let result = self.convert_bytes("logo.png", embedded, 1, &variant, reduce);
            return self.record("logo.file", result);
        }
        match self.convert_file(file, 1, &variant, reduce) {
            Ok(sprite) => Some(sprite),
            Err(message) => {
                self.report("logo.file", message);
                let result = self.convert_bytes("logo.png", embedded, 1, &variant, reduce);
                self.record("logo.file", result)
            }
        }
    }

    fn import_header(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.header.image.as_deref()?;
        let (mode, box_w, box_h) = (self.mode, self.box_w, self.box_h);
        let result = self.convert_file(file, 1, "header", move |sprite| {
            quantize_sprite(&shrink_to_fit(sprite, box_w, box_h), mode)
        });
        self.record("header.image", result)
    }

    fn import_title(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.text.title_image.as_deref()?;
        let (mode, box_w) = (self.mode, self.box_w);
        let box_h = ((self.box_h as f32 * skin.scene.horizon * 0.5) as usize).max(1);
        let variant = format!("title:{box_h}");
        let result = self.convert_file(file, 1, &variant, move |sprite| {
            quantize_sprite(&shrink_to_fit(sprite, box_w, box_h), mode)
        });
        self.record("text.title_image", result)
    }
}

impl ImageSet {
    pub fn load(
        skin: &Skin,
        mode: ColorMode,
        w: usize,
        rows: usize,
        cache_dir: &Path,
    ) -> (ImageSet, Vec<SkinIssue>) {
        ImageSet::import(skin, mode, w, rows, cache_dir, false)
    }

    pub fn load_for_header(
        skin: &Skin,
        mode: ColorMode,
        w: usize,
        rows: usize,
        cache_dir: &Path,
    ) -> (ImageSet, Vec<SkinIssue>) {
        ImageSet::import(skin, mode, w, rows, cache_dir, true)
    }

    fn import(
        skin: &Skin,
        mode: ColorMode,
        w: usize,
        rows: usize,
        cache_dir: &Path,
        is_header: bool,
    ) -> (ImageSet, Vec<SkinIssue>) {
        let mut importer = Importer {
            dir: skin.dir.as_deref(),
            mode,
            box_w: w,
            box_h: rows * 2,
            cache_dir,
            bytes_left: 64 * 1024 * 1024,
            issues: Vec::new(),
        };
        let layers = skin
            .layers
            .iter()
            .enumerate()
            .map(|(index, layer)| importer.import_layer(index, layer, is_header))
            .collect();
        let logo = importer.import_logo(skin);
        let header = match is_header {
            true => importer.import_header(skin),
            false => None,
        };
        let title = importer.import_title(skin);
        let images = ImageSet {
            layers,
            logo,
            header,
            title,
        };
        (images, importer.issues)
    }
}

#[cfg(test)]
mod tests;
