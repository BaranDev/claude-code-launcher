use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Duration;

use png::{ColorType, Decoder, Transformations};

use super::cache::{cache_key, fnv1a, prune_cache, read_cached, write_cached};
use super::{BUILTIN_LOGO_PNG, Layer, Scale, Skin, SkinIssue, resolve_skin_path};
use crate::color::{ANSI16, Rgb, ansi16, palette_entry, xterm256};
use crate::term::ColorMode;

const MAX_DIMENSION: usize = 2048;
const MAX_FRAMES: u32 = 64;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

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

fn extract_file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn explain_file_size(name: &str, size: u64) -> String {
    format!(
        "{name} is {:.1} MB, the limit is 8 MB. Make it smaller in your editor.",
        size as f64 / (1024.0 * 1024.0)
    )
}

pub fn read_png_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let name = extract_file_name(path);
    let unreadable = |error: std::io::Error| format!("{name} could not be read: {error}");
    let metadata = fs::metadata(path).map_err(unreadable)?;
    if !metadata.is_file() {
        return Err(format!("{name} is not a regular file"));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(explain_file_size(&name, metadata.len()));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(unreadable)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    match bytes.len() as u64 > MAX_FILE_BYTES {
        true => Err(explain_file_size(&name, bytes.len() as u64)),
        false => Ok(bytes),
    }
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
    let name = extract_file_name(path);
    let bytes = read_png_bytes(path)?;
    load_sprite_bytes(&name, &bytes, frames)
}

pub fn load_sprite_bytes(name: &str, bytes: &[u8], frames: u32) -> Result<Sprite, String> {
    let (w, h) = read_png_size(name, bytes)?;
    check_frames(name, w, frames)?;
    decode_sprite(name, bytes, w, h, frames)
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

fn compute_scaled_size(
    scale: Scale,
    w: usize,
    h: usize,
    box_w: usize,
    box_h: usize,
) -> (usize, usize) {
    if w == 0 || h == 0 {
        return (w, h);
    }
    let (box_w, box_h) = (box_w.max(1), box_h.max(1));
    let box_is_narrower = box_w * h <= box_h * w;
    let (scaled_w, scaled_h) = match scale {
        Scale::Pixel => (w, h),
        Scale::Factor(factor) => (
            (w as f32 * factor).round() as usize,
            (h as f32 * factor).round() as usize,
        ),
        Scale::Fit if box_is_narrower => (box_w, h * box_w / w),
        Scale::Fit => (w * box_h / h, box_h),
        Scale::Fill if box_is_narrower => ((w * box_h).div_ceil(h), box_h),
        Scale::Fill => (box_w, (h * box_w).div_ceil(w)),
    };
    (
        scaled_w.clamp(1, MAX_DIMENSION),
        scaled_h.clamp(1, MAX_DIMENSION),
    )
}

pub fn fit_sprite(sprite: &Sprite, scale: Scale, box_w: usize, box_h: usize) -> Sprite {
    if sprite.w == 0 || sprite.h == 0 || scale == Scale::Pixel {
        return sprite.clone();
    }
    let (scaled_w, scaled_h) = compute_scaled_size(scale, sprite.w, sprite.h, box_w, box_h);
    let scaled = resize_sprite(sprite, scaled_w, scaled_h);
    match scale {
        Scale::Fill => crop_centered(&scaled, box_w.max(1), box_h.max(1)),
        _ => scaled,
    }
}

#[derive(Clone, Copy, Debug)]
struct Treatment {
    scale: Scale,
    should_shrink_pixels: bool,
    box_w: usize,
    box_h: usize,
    is_logo: bool,
}

impl Treatment {
    fn pick_scale(&self, w: usize, h: usize) -> Scale {
        let fits = w <= self.box_w && h <= self.box_h;
        match (self.scale, self.should_shrink_pixels, fits) {
            (Scale::Pixel, true, false) => Scale::Fit,
            (scale, _, _) => scale,
        }
    }

    fn measure_scaled_size(&self, w: usize, h: usize) -> (usize, usize) {
        compute_scaled_size(self.pick_scale(w, h), w, h, self.box_w, self.box_h)
    }

    fn compute_output_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (scaled_w, scaled_h) = self.measure_scaled_size(w, h);
        match self.pick_scale(w, h) {
            Scale::Fill => (
                scaled_w.min(self.box_w.max(1)),
                scaled_h.min(self.box_h.max(1)),
            ),
            _ => (scaled_w, scaled_h),
        }
    }

    fn compute_budget_bytes(&self, sheet_w: usize, h: usize, frames: u32) -> u64 {
        let frames = u64::from(frames).max(1);
        let (scaled_w, scaled_h) = self.measure_scaled_size(sheet_w / frames as usize, h);
        let output = scaled_w as u64 * scaled_h as u64 * frames * 4;
        output.max((sheet_w * h * 4) as u64)
    }

    fn describe_variant(&self, w: usize, h: usize, frames: u32) -> String {
        let scale_name = match self.pick_scale(w, h) {
            Scale::Pixel => "pixel",
            Scale::Factor(_) => "factor",
            Scale::Fit => "fit",
            Scale::Fill => "fill",
        };
        format!("{scale_name}|{}|{frames}", self.is_logo)
    }

    fn fit_to_box(&self, sprite: Sprite) -> Sprite {
        match self.pick_scale(sprite.w, sprite.h) {
            Scale::Pixel => sprite,
            scale => fit_sprite(&sprite, scale, self.box_w, self.box_h),
        }
    }

    fn apply_color_treatment(&self, sprite: Sprite, mode: ColorMode) -> Sprite {
        match self.is_logo {
            true => threshold_alpha(sprite),
            false => quantize_sprite(&sprite, mode),
        }
    }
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

fn threshold_alpha(mut sprite: Sprite) -> Sprite {
    for pixel in sprite.frames.iter_mut().flatten() {
        pixel.3 = if pixel.3 >= 100 { 255 } else { 0 };
    }
    sprite
}

struct Importer<'a> {
    dir: Option<&'a Path>,
    images: &'a BTreeMap<String, Vec<u8>>,
    is_package: bool,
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

    fn spend_decoded_bytes(&mut self, name: &str, needed: u64) -> Result<(), String> {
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
        treatment: Treatment,
    ) -> Result<Sprite, String> {
        let (w, h) = read_png_size(name, bytes)?;
        check_frames(name, w, frames)?;
        self.spend_decoded_bytes(name, treatment.compute_budget_bytes(w, h, frames))?;
        let frame_w = w / frames as usize;
        let (out_w, out_h) = treatment.compute_output_size(frame_w, h);
        let key_mode = match treatment.is_logo {
            true => ColorMode::TrueColor,
            false => self.mode,
        };
        let variant = treatment.describe_variant(frame_w, h, frames);
        let key = format!(
            "{}-{:x}",
            cache_key(bytes, out_w, out_h, key_mode),
            fnv1a(variant.as_bytes())
        );
        if let Some(hit) = read_cached(self.cache_dir, &key) {
            return Ok(hit);
        }
        let decoded = decode_sprite(name, bytes, w, h, frames)?;
        let sprite = treatment.apply_color_treatment(treatment.fit_to_box(decoded), self.mode);
        write_cached(self.cache_dir, &key, &sprite);
        Ok(sprite)
    }

    fn convert_file(
        &mut self,
        file: &str,
        frames: u32,
        treatment: Treatment,
    ) -> Result<Sprite, String> {
        if let Some(bytes) = self.images.get(file) {
            return self.convert_bytes(file, bytes, frames, treatment);
        }
        let dir = self
            .dir
            .ok_or_else(|| format!("`{file}` is not in [images] and this skin has no folder"))?;
        let path = resolve_skin_path(dir, file)?;
        let bytes = read_png_bytes(&path)?;
        self.convert_bytes(&extract_file_name(&path), &bytes, frames, treatment)
    }

    fn import_layer(&mut self, index: usize, layer: &Layer, is_header: bool) -> Option<Sprite> {
        let Layer::Image(image) = layer else {
            return None;
        };
        let treatment = Treatment {
            scale: image.scale,
            should_shrink_pixels: is_header,
            box_w: self.box_w,
            box_h: self.box_h,
            is_logo: false,
        };
        let result = self.convert_file(&image.file, image.frames, treatment);
        self.record(&format!("layer[{index}].file"), result)
    }

    fn import_logo(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.logo.file.as_deref()?;
        let size = usize::from(skin.logo.size);
        let treatment = Treatment {
            scale: Scale::Pixel,
            should_shrink_pixels: true,
            box_w: size,
            box_h: size,
            is_logo: true,
        };
        let embedded = BUILTIN_LOGO_PNG;
        let has_source = self.dir.is_some() || self.images.contains_key(file);
        if !has_source && self.is_package && skin.logo.is_file_explicit {
            self.report(
                "logo.file",
                format!("`{file}` is not in [images], so the built-in logo is used"),
            );
        }
        if !has_source {
            let result = self.convert_bytes("logo.png", embedded, 1, treatment);
            return self.record("logo.file", result);
        }
        match self.convert_file(file, 1, treatment) {
            Ok(sprite) => Some(sprite),
            Err(message) => {
                self.report("logo.file", message);
                let result = self.convert_bytes("logo.png", embedded, 1, treatment);
                self.record("logo.file", result)
            }
        }
    }

    fn import_art(&mut self, file: &str, path: &str, box_h: usize) -> Option<Sprite> {
        let treatment = Treatment {
            scale: Scale::Pixel,
            should_shrink_pixels: true,
            box_w: self.box_w,
            box_h,
            is_logo: false,
        };
        let result = self.convert_file(file, 1, treatment);
        self.record(path, result)
    }

    fn import_header(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.header.image.as_deref()?;
        self.import_art(file, "header.image", self.box_h)
    }

    fn import_title(&mut self, skin: &Skin) -> Option<Sprite> {
        let file = skin.text.title_image.as_deref()?;
        let box_h = ((self.box_h as f32 * skin.scene.horizon * 0.5) as usize).max(1);
        self.import_art(file, "text.title_image", box_h)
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
            images: &skin.images,
            is_package: skin.is_package(),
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
        prune_cache(cache_dir, 64 * 1024 * 1024, Duration::from_secs(3600));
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
