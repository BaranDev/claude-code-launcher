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

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn read_png_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let name = file_label(path);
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

fn not_a_png(name: &str, error: png::DecodingError) -> String {
    format!("{name} is not a PNG file the launcher can read ({error})")
}

fn read_png_size(name: &str, bytes: &[u8]) -> Result<(usize, usize), String> {
    let reader = Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|error| not_a_png(name, error))?;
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
        .map_err(|error| not_a_png(name, error))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{name} is too large to decode"))?;
    let mut buffer = vec![0; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| not_a_png(name, error))?;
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
    let name = file_label(path);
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
    shrink_pixels: bool,
    box_w: usize,
    box_h: usize,
) -> Sprite {
    match (scale, shrink_pixels) {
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
        self.convert_bytes(&file_label(&path), &bytes, frames, variant, convert)
    }

    fn import_layer(&mut self, index: usize, layer: &Layer, for_header: bool) -> Option<Sprite> {
        let Layer::Image(image) = layer else {
            return None;
        };
        let (scale, mode) = (image.scale, self.mode);
        let (box_w, box_h) = (self.box_w, self.box_h);
        let variant = format!("layer:{scale:?}:{for_header}");
        let result = self.convert_file(&image.file, image.frames, &variant, move |sprite| {
            quantize_sprite(
                &arrange_layer(sprite, scale, for_header, box_w, box_h),
                mode,
            )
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
        for_header: bool,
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
            .map(|(index, layer)| importer.import_layer(index, layer, for_header))
            .collect();
        let logo = importer.import_logo(skin);
        let header = match for_header {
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
mod tests {
    use super::*;
    use crate::color::{ANSI16, Rgb};
    use crate::skin::test_png::{encode_blank, encode_png, encode_rgba, encode_solid};
    use crate::skin::{ImageLayer, Layer, Scale, Skin, builtin_skin};
    use crate::term::ColorMode;
    use std::path::Path;

    const RED: Rgba = Rgba(255, 0, 0, 255);
    const BLUE: Rgba = Rgba(0, 0, 255, 255);

    const GITHUB: [&str; 10] = [
        "0009999000",
        "0999999990",
        "0900990090",
        "9900000099",
        "9900000099",
        "9900000099",
        "9990000999",
        "0999009990",
        "0990009990",
        "0099009000",
    ];

    fn solid_sprite(w: usize, h: usize, pixel: Rgba) -> Sprite {
        Sprite {
            w,
            h,
            frames: vec![vec![pixel; w * h]],
        }
    }

    fn distinct_colors(sprite: &Sprite) -> Vec<Rgba> {
        let mut colors: Vec<Rgba> = sprite.frames.iter().flatten().copied().collect();
        colors.sort_by_key(|pixel| (pixel.0, pixel.1, pixel.2, pixel.3));
        colors.dedup();
        colors
    }

    fn write_file(dir: &Path, name: &str, bytes: &[u8]) {
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    fn image_layer(file: &str) -> ImageLayer {
        ImageLayer {
            file: file.to_string(),
            ..ImageLayer::default()
        }
    }

    fn skin_in(dir: &Path, layers: Vec<ImageLayer>) -> Skin {
        let mut skin = builtin_skin();
        skin.dir = Some(dir.to_path_buf());
        skin.logo.file = None;
        skin.layers = layers.into_iter().map(Layer::Image).collect();
        skin
    }

    fn skin_with_logo(dir: &Path) -> Skin {
        let mut skin = skin_in(dir, vec![]);
        skin.logo.file = Some("logo.png".to_string());
        skin
    }

    fn load_in(skin: &Skin, cache: &Path) -> (ImageSet, Vec<crate::skin::SkinIssue>) {
        ImageSet::load(skin, ColorMode::TrueColor, 34, 8, cache)
    }

    #[test]
    fn refuses_oversized_png_before_decoding() {
        let dir = tempfile::tempdir().unwrap();
        write_file(dir.path(), "ship.png", &encode_blank(4000, 3000));
        let error = load_sprite(&dir.path().join("ship.png"), 1).unwrap_err();
        assert_eq!(
            error,
            "ship.png is 4000x3000, the limit is 2048x2048. Resize it in your editor."
        );
    }

    #[test]
    fn refuses_a_png_that_is_one_pixel_too_wide() {
        let dir = tempfile::tempdir().unwrap();
        write_file(dir.path(), "wide.png", &encode_blank(2049, 1));
        let error = load_sprite(&dir.path().join("wide.png"), 1).unwrap_err();
        assert!(error.contains("2048x2048"), "{error}");
        write_file(dir.path(), "edge.png", &encode_blank(2048, 2048));
        assert!(load_sprite(&dir.path().join("edge.png"), 1).is_ok());
    }

    #[test]
    fn refuses_files_over_eight_megabytes_before_reading_them() {
        let dir = tempfile::tempdir().unwrap();
        write_file(dir.path(), "big.png", &vec![0_u8; 8 * 1024 * 1024 + 1]);
        let error = load_sprite(&dir.path().join("big.png"), 1).unwrap_err();
        assert!(error.starts_with("big.png is 8.0 MB"), "{error}");
        assert!(error.contains("the limit is 8 MB"), "{error}");
    }

    #[test]
    fn reports_files_that_are_not_pngs() {
        let dir = tempfile::tempdir().unwrap();
        write_file(dir.path(), "fake.png", b"not a png at all");
        let error = load_sprite(&dir.path().join("fake.png"), 1).unwrap_err();
        assert!(error.starts_with("fake.png is not a PNG"), "{error}");
        let missing = load_sprite(&dir.path().join("none.png"), 1).unwrap_err();
        assert!(
            missing.starts_with("none.png could not be read"),
            "{missing}"
        );
    }

    #[test]
    fn splits_frames() {
        let dir = tempfile::tempdir().unwrap();
        let data: Vec<u8> = (0..16_u8)
            .flat_map(|index| {
                let frame = (index % 8) / 2;
                [frame * 10 + 10, 0, 0, 255]
            })
            .collect();
        write_file(dir.path(), "walk.png", &encode_rgba(8, 2, &data));
        let sprite = load_sprite(&dir.path().join("walk.png"), 4).unwrap();
        assert_eq!((sprite.w, sprite.h, sprite.frames.len()), (2, 2, 4));
        for (index, frame) in sprite.frames.iter().enumerate() {
            let expected = Rgba(index as u8 * 10 + 10, 0, 0, 255);
            assert_eq!(frame, &vec![expected; 4]);
        }
    }

    #[test]
    fn frames_must_divide_the_width() {
        let dir = tempfile::tempdir().unwrap();
        write_file(dir.path(), "walk.png", &encode_solid(10, 2, [1, 2, 3, 255]));
        let error = load_sprite(&dir.path().join("walk.png"), 4).unwrap_err();
        assert!(error.contains("10 pixels wide"), "{error}");
        assert!(error.contains("4 frames"), "{error}");
        assert!(load_sprite(&dir.path().join("walk.png"), 0).is_err());
    }

    #[test]
    fn decodes_gray_with_alpha() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = encode_png(
            1,
            1,
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Eight,
            &[128, 64],
        );
        write_file(dir.path(), "gray.png", &bytes);
        let sprite = load_sprite(&dir.path().join("gray.png"), 1).unwrap();
        assert_eq!(sprite.frames[0], vec![Rgba(128, 128, 128, 64)]);
    }

    #[test]
    fn pixel_scale_keeps_hard_edges() {
        let sprite = Sprite {
            w: 2,
            h: 2,
            frames: vec![vec![RED, BLUE, BLUE, RED]],
        };
        let scaled = fit_sprite(&sprite, Scale::Factor(2.0), 100, 100);
        assert_eq!((scaled.w, scaled.h), (4, 4));
        assert_eq!(distinct_colors(&scaled), vec![BLUE, RED]);
        assert_eq!(scaled.frames[0][0], RED);
        assert_eq!(scaled.frames[0][2], BLUE);
    }

    #[test]
    fn pixel_scale_leaves_the_size_alone() {
        let sprite = solid_sprite(200, 100, RED);
        let same = fit_sprite(&sprite, Scale::Pixel, 34, 16);
        assert_eq!((same.w, same.h), (200, 100));
    }

    #[test]
    fn fit_never_crops() {
        let sprite = solid_sprite(200, 100, RED);
        let fitted = fit_sprite(&sprite, Scale::Fit, 34, 16);
        assert!(
            fitted.w <= 34 && fitted.h <= 16,
            "{}x{}",
            fitted.w,
            fitted.h
        );
        assert!(fitted.w >= 30, "{}x{}", fitted.w, fitted.h);
        let grown = fit_sprite(&solid_sprite(4, 2, RED), Scale::Fit, 34, 16);
        assert_eq!((grown.w, grown.h), (32, 16));
    }

    #[test]
    fn fill_covers_the_box_and_crops_the_overflow() {
        let sprite = solid_sprite(200, 100, RED);
        let filled = fit_sprite(&sprite, Scale::Fill, 34, 16);
        assert_eq!((filled.w, filled.h), (34, 16));
    }

    #[test]
    fn scaling_keeps_every_frame() {
        let sprite = Sprite {
            w: 1,
            h: 1,
            frames: vec![vec![RED], vec![BLUE]],
        };
        let scaled = fit_sprite(&sprite, Scale::Factor(3.0), 10, 10);
        assert_eq!(scaled.frames.len(), 2);
        assert_eq!(scaled.frames[1], vec![BLUE; 9]);
    }

    #[test]
    fn huge_factors_stay_within_the_image_limit() {
        let sprite = solid_sprite(4, 4, RED);
        let scaled = fit_sprite(&sprite, Scale::Factor(100_000.0), 10, 10);
        assert!(scaled.w <= 2048 && scaled.h <= 2048);
    }

    #[test]
    fn quantize_16_uses_ansi_palette() {
        let pixels: Vec<Rgba> = (0..64)
            .map(|index| Rgba(index * 4, 255 - index * 4, index * 2, 255))
            .collect();
        let sprite = Sprite {
            w: 8,
            h: 8,
            frames: vec![pixels],
        };
        let snapped = quantize_sprite(&sprite, ColorMode::Palette16);
        for pixel in &snapped.frames[0] {
            assert!(
                ANSI16.contains(&Rgb(pixel.0, pixel.1, pixel.2)),
                "{pixel:?}"
            );
        }
    }

    #[test]
    fn quantize_256_snaps_to_the_cube() {
        let sprite = solid_sprite(1, 1, Rgba(250, 40, 110, 255));
        let snapped = quantize_sprite(&sprite, ColorMode::Palette256);
        let Rgba(r, g, b, _) = snapped.frames[0][0];
        assert_eq!(
            crate::color::xterm256(Rgb(r, g, b)),
            crate::color::xterm256(Rgb(250, 40, 110))
        );
        assert_ne!((r, g, b), (250, 40, 110));
    }

    #[test]
    fn quantize_keeps_alpha_and_leaves_truecolor_alone() {
        let sprite = solid_sprite(1, 1, Rgba(250, 40, 110, 77));
        assert_eq!(quantize_sprite(&sprite, ColorMode::TrueColor), sprite);
        let snapped = quantize_sprite(&sprite, ColorMode::Palette16);
        assert_eq!(snapped.frames[0][0].3, 77);
    }

    #[test]
    fn layers_import_with_scale_and_frames() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(dir.path(), "ship.png", &encode_solid(8, 2, [9, 9, 9, 255]));
        let mut layer = image_layer("ship.png");
        layer.frames = 4;
        layer.scale = Scale::Factor(2.0);
        let (images, issues) = load_in(&skin_in(dir.path(), vec![layer]), cache.path());
        assert!(issues.is_empty(), "{issues:?}");
        let sprite = images.layers[0].as_ref().unwrap();
        assert_eq!((sprite.w, sprite.h, sprite.frames.len()), (4, 4, 4));
    }

    #[test]
    fn a_failed_image_becomes_an_issue_and_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(dir.path(), "good.png", &encode_solid(2, 2, [1, 1, 1, 255]));
        let layers = vec![
            image_layer("missing.png"),
            image_layer("good.png"),
            image_layer("../escape.png"),
        ];
        let (images, issues) = load_in(&skin_in(dir.path(), layers), cache.path());
        assert!(images.layers[0].is_none());
        assert!(images.layers[1].is_some());
        assert!(images.layers[2].is_none());
        let paths: Vec<&str> = issues.iter().map(|issue| issue.path.as_str()).collect();
        assert!(paths.contains(&"layer[0].file"), "{paths:?}");
        assert!(paths.contains(&"layer[2].file"), "{paths:?}");
        assert!(!paths.contains(&"layer[1].file"), "{paths:?}");
    }

    #[test]
    fn layer_indexes_follow_the_skin_layers() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(dir.path(), "good.png", &encode_solid(2, 2, [1, 1, 1, 255]));
        let mut skin = builtin_skin();
        skin.dir = Some(dir.path().to_path_buf());
        skin.layers.push(Layer::Image(image_layer("good.png")));
        let (images, _) = load_in(&skin, cache.path());
        assert_eq!(images.layers.len(), skin.layers.len());
        assert!(images.layers.last().unwrap().is_some());
        assert!(images.layers[0].is_none());
    }

    #[test]
    fn more_than_64_frames_is_an_issue() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "strip.png",
            &encode_solid(130, 1, [1, 1, 1, 255]),
        );
        let mut layer = image_layer("strip.png");
        layer.frames = 65;
        let (images, issues) = load_in(&skin_in(dir.path(), vec![layer]), cache.path());
        assert!(images.layers[0].is_none());
        assert!(issues[0].message.contains("64 frames"), "{issues:?}");
    }

    #[test]
    fn decoded_pixels_are_capped_at_64_megabytes_per_skin() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let names = ["a.png", "b.png", "c.png", "d.png", "e.png"];
        let layers = names
            .iter()
            .map(|name| {
                write_file(dir.path(), name, &encode_blank(2048, 2048));
                let mut layer = image_layer(name);
                layer.scale = Scale::Fit;
                layer
            })
            .collect();
        let (images, issues) = load_in(&skin_in(dir.path(), layers), cache.path());
        let loaded = images
            .layers
            .iter()
            .filter(|sprite| sprite.is_some())
            .count();
        assert_eq!(loaded, 4);
        assert!(images.layers[4].is_none());
        assert!(
            issues.iter().any(|issue| issue.message.contains("64 MB")),
            "{issues:?}"
        );
    }

    #[test]
    fn cache_hit_skips_decode() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "ship.png",
            &encode_solid(2, 2, [200, 100, 50, 255]),
        );
        let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
        let (first, _) = load_in(&skin, cache.path());
        assert_eq!(
            first.layers[0].as_ref().unwrap().frames[0][0],
            Rgba(200, 100, 50, 255)
        );
        let cached: Vec<_> = std::fs::read_dir(cache.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "bin"))
            .collect();
        assert_eq!(cached.len(), 1, "{cached:?}");
        let mut bytes = std::fs::read(&cached[0]).unwrap();
        bytes[12] = 7;
        std::fs::write(&cached[0], bytes).unwrap();
        let (second, _) = load_in(&skin, cache.path());
        assert_eq!(second.layers[0].as_ref().unwrap().frames[0][0].0, 7);
    }

    #[test]
    fn cache_misses_when_the_target_size_changes() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(dir.path(), "ship.png", &encode_solid(8, 8, [1, 2, 3, 255]));
        let mut layer = image_layer("ship.png");
        layer.scale = Scale::Fit;
        let skin = skin_in(dir.path(), vec![layer]);
        let (small, _) = ImageSet::load(&skin, ColorMode::TrueColor, 4, 2, cache.path());
        let (large, _) = ImageSet::load(&skin, ColorMode::TrueColor, 16, 8, cache.path());
        assert_eq!(small.layers[0].as_ref().unwrap().w, 4);
        assert_eq!(large.layers[0].as_ref().unwrap().w, 16);
    }

    #[test]
    fn a_broken_cache_never_fails_the_load() {
        let dir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        write_file(dir.path(), "ship.png", &encode_solid(2, 2, [1, 2, 3, 255]));
        let blocker = scratch.path().join("cache");
        std::fs::write(&blocker, "a file, not a folder").unwrap();
        let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
        let (images, issues) = load_in(&skin, &blocker);
        assert!(images.layers[0].is_some());
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn a_missing_cache_folder_is_created() {
        let dir = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        write_file(dir.path(), "ship.png", &encode_solid(2, 2, [1, 2, 3, 255]));
        let cache = scratch.path().join("deep").join("cache");
        let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
        load_in(&skin, &cache);
        assert!(cache.is_dir());
    }

    #[test]
    fn default_logo_matches_python_mark() {
        let cache = tempfile::tempdir().unwrap();
        let skin = builtin_skin();
        let (images, issues) = load_in(&skin, cache.path());
        assert!(issues.is_empty(), "{issues:?}");
        let logo = images.logo.unwrap();
        assert_eq!((logo.w, logo.h), (10, 10));
        for (y, row) in GITHUB.iter().enumerate() {
            for (x, mark) in row.chars().enumerate() {
                let filled = logo.frames[0][y * 10 + x].3 > 0;
                assert_eq!(filled, mark == '9', "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn big_logo_shrinks_to_size() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "logo.png",
            &encode_solid(512, 512, [255, 255, 255, 255]),
        );
        let skin = skin_with_logo(dir.path());
        let (images, issues) = load_in(&skin, cache.path());
        assert!(issues.is_empty(), "{issues:?}");
        let logo = images.logo.unwrap();
        assert_eq!((logo.w, logo.h), (10, 10));
    }

    #[test]
    fn logo_alpha_is_thresholded_at_100() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let data = [[1, 1, 1, 99], [1, 1, 1, 100], [1, 1, 1, 255], [1, 1, 1, 0]].concat();
        write_file(dir.path(), "logo.png", &encode_rgba(4, 1, &data));
        let (images, _) = load_in(&skin_with_logo(dir.path()), cache.path());
        let alphas: Vec<u8> = images.logo.unwrap().frames[0].iter().map(|p| p.3).collect();
        assert_eq!(alphas, vec![0, 255, 255, 0]);
    }

    #[test]
    fn a_missing_logo_falls_back_to_the_embedded_one_with_an_issue() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let (images, issues) = load_in(&skin_with_logo(dir.path()), cache.path());
        let logo = images.logo.unwrap();
        assert_eq!((logo.w, logo.h), (10, 10));
        assert!(logo.frames[0].iter().any(|pixel| pixel.3 > 0));
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].path, "logo.file");
    }

    #[test]
    fn an_oversized_logo_falls_back_with_an_issue() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(dir.path(), "logo.png", &encode_blank(4000, 3000));
        let (images, issues) = load_in(&skin_with_logo(dir.path()), cache.path());
        assert!(images.logo.is_some());
        assert!(issues[0].message.contains("2048x2048"), "{issues:?}");
    }

    #[test]
    fn no_logo_file_means_no_logo() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let mut skin = skin_in(dir.path(), vec![]);
        skin.logo.file = None;
        let (images, issues) = load_in(&skin, cache.path());
        assert!(images.logo.is_none());
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn header_set_fits_pixel_layers_down() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "ship.png",
            &encode_solid(200, 100, [1, 2, 3, 255]),
        );
        write_file(dir.path(), "dot.png", &encode_solid(4, 2, [1, 2, 3, 255]));
        let layers = vec![image_layer("ship.png"), image_layer("dot.png")];
        let skin = skin_in(dir.path(), layers);
        let (full, _) = load_in(&skin, cache.path());
        let (header, _) =
            ImageSet::load_for_header(&skin, ColorMode::TrueColor, 34, 8, cache.path());
        let full_ship = full.layers[0].as_ref().unwrap();
        assert_eq!((full_ship.w, full_ship.h), (200, 100));
        let header_ship = header.layers[0].as_ref().unwrap();
        assert!(header_ship.w <= 34 && header_ship.h <= 16);
        let header_dot = header.layers[1].as_ref().unwrap();
        assert_eq!((header_dot.w, header_dot.h), (4, 2));
    }

    #[test]
    fn header_and_title_images_load_when_the_skin_asks() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "header.png",
            &encode_solid(100, 40, [1, 2, 3, 255]),
        );
        write_file(
            dir.path(),
            "title.png",
            &encode_solid(30, 4, [4, 5, 6, 255]),
        );
        let mut skin = skin_in(dir.path(), vec![]);
        skin.header.image = Some("header.png".to_string());
        skin.text.title_image = Some("title.png".to_string());
        let (header_set, issues) =
            ImageSet::load_for_header(&skin, ColorMode::TrueColor, 34, 8, cache.path());
        assert!(issues.is_empty(), "{issues:?}");
        let header = header_set.header.unwrap();
        assert!(header.w <= 34 && header.h <= 16);
        let title = header_set.title.unwrap();
        assert_eq!((title.w, title.h), (30, 4));
        let (intro_set, _) = load_in(&skin, cache.path());
        assert!(intro_set.header.is_none());
        assert!(intro_set.title.is_some());
    }

    #[test]
    fn layers_are_quantized_to_the_color_mode() {
        let dir = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write_file(
            dir.path(),
            "ship.png",
            &encode_solid(2, 2, [250, 40, 110, 255]),
        );
        let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
        let (images, _) = ImageSet::load(&skin, ColorMode::Palette16, 34, 8, cache.path());
        let Rgba(r, g, b, _) = images.layers[0].as_ref().unwrap().frames[0][0];
        assert!(ANSI16.contains(&Rgb(r, g, b)));
    }
}
