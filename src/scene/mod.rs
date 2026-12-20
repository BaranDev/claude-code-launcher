mod font;
mod layers;
pub mod logo;

use crate::canvas::Canvas;
use crate::color::{Rgb, mix, ramp};
use crate::skin::{Anchor, ImageLayer, Layer, Skin, Sprite};

pub use crate::skin::ImageSet;
pub use font::{has_glyph, title_width};
use layers::{Pen, Stage};
pub use logo::{draw_logo, logo_cells};

pub struct Frame {
    pub t: f32,
    pub rise: f32,
    pub lift: f32,
    pub cam: usize,
    pub fade: f32,
    pub title_alpha: Vec<f32>,
}

impl Frame {
    pub fn at(t: f32) -> Frame {
        Frame {
            t,
            rise: 1.0,
            lift: 0.0,
            cam: 0,
            fade: 0.0,
            title_alpha: Vec::new(),
        }
    }
}

pub(crate) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
        Rng(mixed | 1)
    }

    fn next_bits(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        let unit = (self.next_bits() >> 40) as f32 / 16_777_216.0;
        low + (high - low) * unit
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.next_bits() % limit.max(1) as u64) as usize
    }
}

pub(crate) struct Star {
    pub x: usize,
    pub y: usize,
    pub phase: f32,
    pub brightness: f32,
}

enum Prepared {
    Nothing,
    SkyRows(Vec<Rgb>),
    Stars(Vec<Star>),
    Ridge(Vec<usize>),
    FloorRows(Vec<Rgb>),
}

pub struct Scene {
    w: usize,
    rows: usize,
    stage: Stage,
    prepared: Vec<Prepared>,
}

impl Scene {
    pub fn new(skin: &Skin, w: usize, rows: usize) -> Scene {
        let stage = Stage::new(w, rows, skin.scene.horizon);
        let prepared = skin
            .layers
            .iter()
            .map(|layer| prepare_layer(layer, &stage))
            .collect();
        Scene {
            w,
            rows,
            stage,
            prepared,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn render(&self, skin: &Skin, images: &ImageSet, frame: &Frame) -> Canvas {
        let canvas = Canvas::new(self.w, self.rows * 2, skin.colors.background);
        let mut pen = Pen::new(canvas, &self.stage, frame.t, frame.cam);
        match &images.header {
            Some(sprite) => draw_header_image(&mut pen, sprite),
            None => self.draw_layers(&mut pen, skin, images, frame),
        }
        let mut canvas = pen.into_canvas();
        darken_canvas(&mut canvas, frame.fade);
        canvas
    }

    fn draw_layers(&self, pen: &mut Pen, skin: &Skin, images: &ImageSet, frame: &Frame) {
        for (index, (layer, prepared)) in skin.layers.iter().zip(&self.prepared).enumerate() {
            let sprite = images.layers.get(index).and_then(Option::as_ref);
            let art = Art {
                sprite,
                title: images.title.as_ref(),
            };
            draw_layer(pen, skin, frame, layer, prepared, &art);
        }
    }
}

struct Art<'a> {
    sprite: Option<&'a Sprite>,
    title: Option<&'a Sprite>,
}

fn draw_header_image(pen: &mut Pen, sprite: &Sprite) {
    let layer = ImageLayer {
        anchor: Anchor::Center,
        ..ImageLayer::default()
    };
    pen.draw_image(sprite, &layer);
}

fn prepare_layer(layer: &Layer, stage: &Stage) -> Prepared {
    match layer {
        Layer::Sky { colors } => Prepared::SkyRows(
            (0..stage.hz)
                .map(|y| ramp(colors, y as f32 / stage.hz.saturating_sub(1).max(1) as f32))
                .collect(),
        ),
        Layer::Stars { density, .. } => Prepared::Stars(make_stars(stage, *density)),
        Layer::Mountains { peaks, .. } => Prepared::Ridge(make_ridge(stage, peaks)),
        Layer::Grid { floor, .. } => Prepared::FloorRows(
            (0..=stage.g)
                .map(|d| ramp(floor, d as f32 / stage.g.max(1) as f32))
                .collect(),
        ),
        _ => Prepared::Nothing,
    }
}

fn make_stars(stage: &Stage, density: f32) -> Vec<Star> {
    let mut rng = Rng::new(7);
    let top = ((stage.hz as f32 * 0.8) as usize).max(1);
    let count = ((stage.w * stage.hz / 45) as f32 * density) as usize;
    (0..count)
        .map(|_| Star {
            x: rng.below(stage.w),
            y: rng.below(top),
            phase: rng.between(0.0, 6.3),
            brightness: rng.between(0.35, 1.0),
        })
        .collect()
}

fn make_ridge(stage: &Stage, peaks: &[[f32; 2]]) -> Vec<usize> {
    if stage.w < 60 {
        return vec![0; stage.w];
    }
    let sky_height = stage.hz as f32;
    (0..stage.w)
        .map(|x| {
            let column = x as f32 / stage.w as f32;
            let tallest = peaks
                .iter()
                .map(|[position, height]| {
                    height * sky_height - (column - position).abs() * sky_height * 2.2
                })
                .fold(0.0_f32, f32::max);
            tallest as usize
        })
        .collect()
}

fn draw_layer(
    pen: &mut Pen,
    skin: &Skin,
    frame: &Frame,
    layer: &Layer,
    prepared: &Prepared,
    art: &Art,
) {
    match (layer, prepared) {
        (Layer::Sky { .. }, Prepared::SkyRows(rows)) => pen.draw_sky(rows),
        (
            Layer::Stars {
                twinkle, parallax, ..
            },
            Prepared::Stars(stars),
        ) => pen.draw_stars(stars, *twinkle, *parallax),
        (
            Layer::Meteors {
                every_s,
                parallax,
                trail,
            },
            _,
        ) => pen.draw_meteors(*every_s, *parallax, *trail),
        (
            Layer::Sun {
                size,
                stripes,
                colors,
                glow,
            },
            _,
        ) => pen.draw_sun(frame, *size, *stripes, colors, *glow),
        (
            Layer::Mountains {
                color, rim, shade, ..
            },
            Prepared::Ridge(ridge),
        ) => pen.draw_mountains(ridge, *color, *rim, *shade),
        (Layer::Horizon { color, pulse }, _) => pen.draw_horizon(*color, *pulse),
        (Layer::Grid { color, speed, .. }, Prepared::FloorRows(floor)) => {
            pen.draw_grid(floor, *color, skin.colors.accent, *speed)
        }
        (Layer::Title { chrome }, _) => match art.title {
            Some(sprite) => pen.draw_title_image(sprite, &frame.title_alpha),
            None => pen.draw_title(
                &skin.text.title_lines(),
                chrome,
                skin.colors.shadow,
                &frame.title_alpha,
            ),
        },
        (Layer::Image(layer), _) => art
            .sprite
            .iter()
            .for_each(|sprite| pen.draw_image(sprite, layer)),
        _ => {}
    }
}

pub fn darken_canvas(canvas: &mut Canvas, fade: f32) {
    if fade <= 0.0 {
        return;
    }
    let black = Rgb(0, 0, 0);
    for y in 0..canvas.h {
        for x in 0..canvas.w {
            let darker = mix(canvas.get(x, y), black, fade.min(1.0));
            canvas.set(x, y, darker);
        }
    }
}

#[cfg(test)]
mod tests;
