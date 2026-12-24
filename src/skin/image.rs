use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use super::cache::{cache_key, fnv1a, prune_cache, read_cached, write_cached};
use super::{BUILTIN_LOGO_PNG, Layer, Scale, Skin, SkinIssue, resolve_skin_path};
use crate::term::ColorMode;

mod decode;
mod fit;

use decode::{check_frames, decode_sprite, extract_file_name, read_png_size};
pub use decode::{load_small_picture, load_sprite, load_sprite_bytes, read_png_bytes};
use fit::Treatment;
pub use fit::{fit_sprite, quantize_sprite};

const MAX_DIMENSION: usize = 2048;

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

fn is_worth_caching(mode: ColorMode, pixels: usize) -> bool {
    mode != ColorMode::TrueColor || pixels > 256 * 1024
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
        let decode = || {
            let decoded = decode_sprite(name, bytes, w, h, frames)?;
            Ok(treatment.apply_color_treatment(treatment.fit_to_box(decoded), self.mode))
        };
        if !is_worth_caching(self.mode, w * h) {
            return decode();
        }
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
        let sprite = decode()?;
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
