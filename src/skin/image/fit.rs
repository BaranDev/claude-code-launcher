use super::{MAX_DIMENSION, Rgba, Sprite};
use crate::color::{ANSI16, Rgb, ansi16, palette_entry, xterm256};
use crate::skin::Scale;
use crate::term::ColorMode;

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

pub(super) fn compute_scaled_size(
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
pub(super) struct Treatment {
    pub(super) scale: Scale,
    pub(super) should_shrink_pixels: bool,
    pub(super) box_w: usize,
    pub(super) box_h: usize,
    pub(super) is_logo: bool,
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

    pub(super) fn compute_output_size(&self, w: usize, h: usize) -> (usize, usize) {
        let (scaled_w, scaled_h) = self.measure_scaled_size(w, h);
        match self.pick_scale(w, h) {
            Scale::Fill => (
                scaled_w.min(self.box_w.max(1)),
                scaled_h.min(self.box_h.max(1)),
            ),
            _ => (scaled_w, scaled_h),
        }
    }

    pub(super) fn compute_budget_bytes(&self, sheet_w: usize, h: usize, frames: u32) -> u64 {
        let frames = u64::from(frames).max(1);
        let (scaled_w, scaled_h) = self.measure_scaled_size(sheet_w / frames as usize, h);
        let output = scaled_w as u64 * scaled_h as u64 * frames * 4;
        output.max((sheet_w * h * 4) as u64)
    }

    pub(super) fn describe_variant(&self, w: usize, h: usize, frames: u32) -> String {
        let scale_name = match self.pick_scale(w, h) {
            Scale::Pixel => "pixel",
            Scale::Factor(_) => "factor",
            Scale::Fit => "fit",
            Scale::Fill => "fill",
        };
        format!("{scale_name}|{}|{frames}", self.is_logo)
    }

    pub(super) fn fit_to_box(&self, sprite: Sprite) -> Sprite {
        match self.pick_scale(sprite.w, sprite.h) {
            Scale::Pixel => sprite,
            scale => fit_sprite(&sprite, scale, self.box_w, self.box_h),
        }
    }

    pub(super) fn apply_color_treatment(&self, sprite: Sprite, mode: ColorMode) -> Sprite {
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
