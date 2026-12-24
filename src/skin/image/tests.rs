use super::fit::compute_scaled_size;
use super::*;
use crate::color::{ANSI16, Rgb};
use crate::skin::test_png::{encode_blank, encode_png, encode_rgba, encode_solid};
use crate::skin::{ImageLayer, Layer, Scale, Skin, builtin_skin};
use crate::term::ColorMode;
use std::path::Path;

const RED: Rgba = Rgba(255, 0, 0, 255);
const BLUE: Rgba = Rgba(0, 0, 255, 255);

const SUN: [&str; 14] = [
    "000009999900000",
    "000999999999000",
    "009999999999900",
    "099999999999990",
    "099999999999990",
    "999999999999999",
    "999999999999999",
    "000000000000000",
    "999999999999999",
    "999999999999999",
    "000000000000000",
    "099999999999990",
    "000000000000000",
    "000999999999000",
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
        &encode_solid(600, 600, [200, 100, 50, 255]),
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
    write_file(
        dir.path(),
        "ship.png",
        &encode_solid(800, 800, [1, 2, 3, 255]),
    );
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
    write_file(
        dir.path(),
        "ship.png",
        &encode_solid(600, 600, [1, 2, 3, 255]),
    );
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
    write_file(
        dir.path(),
        "ship.png",
        &encode_solid(600, 600, [1, 2, 3, 255]),
    );
    let cache = scratch.path().join("deep").join("cache");
    let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
    load_in(&skin, &cache);
    assert!(cache.is_dir());
}

#[test]
fn default_logo_is_the_striped_sun() {
    let cache = tempfile::tempdir().unwrap();
    let skin = builtin_skin();
    let (images, issues) = load_in(&skin, cache.path());
    assert!(issues.is_empty(), "{issues:?}");
    let logo = images.logo.unwrap();
    assert_eq!((logo.w, logo.h), (15, 14));
    for (y, row) in SUN.iter().enumerate() {
        for (x, mark) in row.chars().enumerate() {
            let filled = logo.frames[0][y * 15 + x].3 > 0;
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
    assert_eq!((logo.w, logo.h), (15, 15));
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
    assert_eq!((logo.w, logo.h), (15, 14));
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
    let (header, _) = ImageSet::load_for_header(&skin, ColorMode::TrueColor, 34, 8, cache.path());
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

#[test]
fn compute_scaled_size_follows_each_scale() {
    assert_eq!(
        compute_scaled_size(Scale::Pixel, 200, 100, 34, 16),
        (200, 100)
    );
    assert_eq!(
        compute_scaled_size(Scale::Factor(1000.0), 1, 1, 34, 16),
        (1000, 1000)
    );
    assert_eq!(
        compute_scaled_size(Scale::Factor(100_000.0), 4, 4, 34, 16),
        (2048, 2048)
    );
    assert_eq!(compute_scaled_size(Scale::Fit, 200, 100, 34, 16), (32, 16));
    assert_eq!(compute_scaled_size(Scale::Fit, 4, 2, 34, 16), (32, 16));
    assert_eq!(compute_scaled_size(Scale::Fill, 200, 100, 34, 16), (34, 17));
}

#[test]
fn a_tiny_sheet_scaled_up_is_charged_for_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    write_file(dir.path(), "dust.png", &encode_solid(64, 1, [1, 1, 1, 255]));
    let mut layer = image_layer("dust.png");
    layer.frames = 64;
    layer.scale = Scale::Factor(1000.0);
    let (images, issues) = load_in(&skin_in(dir.path(), vec![layer]), cache.path());
    assert!(images.layers[0].is_none());
    assert!(issues[0].message.contains("64 MB"), "{issues:?}");
    let written = std::fs::read_dir(cache.path()).unwrap().count();
    assert_eq!(written, 0);
}

#[test]
fn cache_hits_count_against_the_budget() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    write_file(dir.path(), "dust.png", &encode_solid(64, 1, [1, 1, 1, 255]));
    let layers: Vec<ImageLayer> = (0..3)
        .map(|_| {
            let mut layer = image_layer("dust.png");
            layer.frames = 64;
            layer.scale = Scale::Factor(300.0);
            layer
        })
        .collect();
    let skin = skin_in(dir.path(), layers);
    for _ in 0..2 {
        let (images, issues) = load_in(&skin, cache.path());
        assert!(images.layers[1].is_some());
        assert!(images.layers[2].is_none());
        assert!(issues[0].message.contains("64 MB"), "{issues:?}");
    }
}

#[test]
fn cache_entries_do_not_depend_on_the_terminal_size() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    write_file(dir.path(), "ship.png", &encode_solid(4, 4, [1, 2, 3, 255]));
    write_file(
        dir.path(),
        "logo.png",
        &encode_solid(16, 16, [9, 9, 9, 255]),
    );
    let mut skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
    skin.logo.file = Some("logo.png".to_string());
    for (w, rows) in [(34, 8), (50, 12), (120, 30)] {
        ImageSet::load(&skin, ColorMode::Palette256, w, rows, cache.path());
    }
    let entries = std::fs::read_dir(cache.path()).unwrap().count();
    assert_eq!(entries, 2);
}

#[test]
fn a_load_prunes_stale_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    write_file(dir.path(), "ship.png", &encode_solid(2, 2, [1, 2, 3, 255]));
    let stale = cache.path().join("killed.tmp");
    std::fs::write(&stale, "half a write").unwrap();
    let two_hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    std::fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(two_hours_ago)
        .unwrap();
    load_in(
        &skin_in(dir.path(), vec![image_layer("ship.png")]),
        cache.path(),
    );
    assert!(!stale.exists());
}

#[test]
fn a_directory_named_like_a_png_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("ship.png")).unwrap();
    let error = load_sprite(&dir.path().join("ship.png"), 1).unwrap_err();
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn a_small_picture_averages_blocks_and_ignores_clear_pixels() {
    let row = [
        [255, 0, 0, 255],
        [0, 0, 0, 0],
        [10, 20, 30, 255],
        [30, 40, 50, 255],
    ];
    let bytes = encode_rgba(4, 2, &[row, row].concat().concat());
    let small = load_small_picture("sky.png", &bytes, 2).unwrap();
    assert_eq!((small.w, small.h), (2, 1));
    assert_eq!(
        small.frames,
        vec![vec![Rgba(255, 0, 0, 127), Rgba(20, 30, 40, 255)]]
    );
    let same = load_small_picture("sky.png", &bytes, 4).unwrap();
    assert_eq!((same.w, same.h), (4, 2));
}

#[test]
fn small_pictures_leave_no_files_in_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    write_file(dir.path(), "ship.png", &encode_solid(2, 2, [1, 2, 3, 255]));
    let skin = skin_in(dir.path(), vec![image_layer("ship.png")]);
    let (images, _) = load_in(&skin, cache.path());
    assert!(images.layers[0].is_some());
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
}
