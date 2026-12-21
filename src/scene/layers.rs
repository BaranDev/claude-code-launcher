use super::font::{GLYPH_HEIGHT, GLYPH_PITCH, GLYPH_WIDTH, glyph, title_width, title_width_for};
use super::{Frame, Rng, Star};
use crate::canvas::Canvas;
use crate::color::{Rgb, mix, ramp};
use crate::skin::{Anchor, ImageLayer, Rgba, Sprite};

const WHITE: Rgb = Rgb(255, 255, 255);

pub(super) struct Stage {
    pub w: usize,
    pub hz: usize,
    pub g: usize,
    pub cx: f32,
    pub scale: usize,
}

impl Stage {
    pub fn new(w: usize, rows: usize, horizon: f32) -> Stage {
        let p = rows * 2;
        let hz = (p as f32 * horizon.clamp(0.0, 1.0)) as usize;
        Stage {
            w,
            hz,
            g: p - hz,
            cx: w as f32 / 2.0,
            scale: if w >= 90 && p >= 56 { 2 } else { 1 },
        }
    }
}

fn choose_frame(count: usize, fps: f32, t: f32) -> usize {
    if count <= 1 || fps <= 0.0 {
        return 0;
    }
    (t * fps).max(0.0) as usize % count
}

fn anchored_origin(
    anchor: Anchor,
    area: (isize, isize),
    size: (isize, isize),
    offset: [i32; 2],
) -> (isize, isize) {
    let (across, down) = match anchor {
        Anchor::TopLeft => (0, 0),
        Anchor::Top => (1, 0),
        Anchor::TopRight => (2, 0),
        Anchor::Left => (0, 1),
        Anchor::Center => (1, 1),
        Anchor::Right => (2, 1),
        Anchor::BottomLeft => (0, 2),
        Anchor::Bottom => (1, 2),
        Anchor::BottomRight => (2, 2),
    };
    (
        (area.0 - size.0) * across / 2 + offset[0] as isize,
        (area.1 - size.1) * down / 2 + offset[1] as isize,
    )
}

fn list_tile_origins(origin: isize, speed: f32, t: f32, extent: isize, area: isize) -> Vec<isize> {
    if speed == 0.0 {
        return vec![origin];
    }
    let extent = extent.max(1);
    let shift = (speed * t).floor() as isize;
    let first = (origin + shift).rem_euclid(extent) - extent;
    (0..)
        .map(|tile| first + tile * extent)
        .take_while(|start| *start < area)
        .collect()
}

fn compute_mean_alpha(alphas: &[f32]) -> f32 {
    if alphas.is_empty() {
        return 1.0;
    }
    (alphas.iter().sum::<f32>() / alphas.len() as f32).min(1.0)
}

pub(super) struct Pen<'a> {
    canvas: Canvas,
    stage: &'a Stage,
    t: f32,
    cam: isize,
}

impl<'a> Pen<'a> {
    pub fn new(canvas: Canvas, stage: &'a Stage, t: f32, cam: usize) -> Pen<'a> {
        Pen {
            canvas,
            stage,
            t,
            cam: cam as isize,
        }
    }

    pub fn into_canvas(self) -> Canvas {
        self.canvas
    }

    fn parallax_shift(&self, parallax: f32) -> isize {
        (self.cam as f32 * parallax).round() as isize
    }

    fn cell(x: isize, y: isize, shift: isize) -> Option<(usize, usize)> {
        let screen_y = y - shift;
        if x < 0 || screen_y < 0 {
            return None;
        }
        Some((x as usize, screen_y as usize))
    }

    fn paint(&mut self, x: isize, y: isize, shift: isize, color: Rgb) {
        if let Some((cx, cy)) = Pen::cell(x, y, shift) {
            self.canvas.set(cx, cy, color);
        }
    }

    fn blend(&mut self, x: isize, y: isize, shift: isize, color: Rgb, alpha: f32) {
        if let Some((cx, cy)) = Pen::cell(x, y, shift) {
            self.canvas.blend(cx, cy, color, alpha);
        }
    }

    fn paint_row(&mut self, y: isize, color: Rgb) {
        for x in 0..self.stage.w as isize {
            self.paint(x, y, self.cam, color);
        }
    }

    fn pulse(&self) -> f32 {
        0.5 + 0.5 * (self.t * 2.2).sin()
    }

    pub fn draw_sky(&mut self, rows: &[Rgb]) {
        for (y, color) in rows.iter().enumerate() {
            self.paint_row(y as isize, *color);
        }
    }

    pub fn draw_stars(&mut self, stars: &[Star], twinkle: f32, parallax: f32) {
        let shift = self.parallax_shift(parallax);
        let fade = (self.t / 0.8).min(1.0);
        for star in stars.iter().filter(|star| star.y < self.stage.hz) {
            let wave = (1.0 - twinkle) + twinkle * (self.t * 3.0 + star.phase).sin();
            let alpha = (star.brightness * fade * wave).clamp(0.0, 1.0);
            self.blend(star.x as isize, star.y as isize, shift, WHITE, alpha);
        }
    }

    pub fn draw_meteors(&mut self, every: f32, parallax: f32, trail: Rgb) {
        let shift = self.parallax_shift(parallax);
        let current = (self.t / every) as i64;
        for k in current - 1..current + 1 {
            self.draw_meteor(k, every, shift, trail);
        }
    }

    fn draw_meteor(&mut self, k: i64, every: f32, shift: isize, trail_color: Rgb) {
        let mut rng = Rng::new((k as u64).wrapping_mul(7919));
        let born = k as f32 * every + rng.between(0.0, 1.2 * every / 2.6);
        let age = self.t - born;
        if born < 2.2 || !(0.0..0.8).contains(&age) {
            return;
        }
        let w = self.stage.w as f32;
        let hz = self.stage.hz as f32;
        let x0 = rng.between(0.15, 0.85) * w;
        let y0 = rng.between(0.02, 0.35) * hz;
        let direction = if rng.below(2) == 0 { -1.0 } else { 1.0 };
        let vx = direction * w * rng.between(0.4, 0.6);
        let vy = hz * rng.between(0.3, 0.5);
        for i in 0..10 {
            let trail = age - i as f32 * 0.012;
            let x = (x0 + vx * trail) as isize;
            let y = (y0 + vy * trail) as isize;
            if x < 0 || x >= self.stage.w as isize || y < 0 || y >= self.stage.hz as isize {
                continue;
            }
            let fraction = i as f32 / 10.0;
            let color = mix(WHITE, trail_color, fraction);
            self.blend(x, y, shift, color, (1.0 - age / 0.8) * (1.0 - fraction));
        }
    }

    pub fn draw_sun(&mut self, frame: &Frame, size: f32, stripes: bool, colors: &[Rgb], glow: Rgb) {
        let stage = self.stage;
        let hz = stage.hz as f32;
        let radius = (stage.w as f32 * size).min(hz * 0.55);
        if radius <= 0.0 {
            return;
        }
        let period = (radius / 4.0).max(3.0);
        let start = hz + radius * 1.05;
        let end = hz - radius * 0.4;
        let cy = start + (end - start) * frame.rise - frame.lift * radius;
        let first_row = ((cy - radius - 3.0) as isize).max(0);
        let last_row = ((cy + radius + 4.0) as isize).min(stage.hz as isize);
        let first_col = ((stage.cx - radius - 4.0) as isize).max(0);
        let last_col = ((stage.cx + radius + 5.0) as isize).min(stage.w as isize);
        for y in first_row..last_row {
            let dy = y as f32 + 0.5 - cy;
            let v = (y as f32 + 0.5 - (cy - radius)) / (2.0 * radius);
            let stripe_cut = (v - 0.3) / 0.7 * period * 0.8;
            let gap = stripes
                && radius >= 8.0
                && v > 0.3
                && (y as f32 + self.t * 6.0) % period < stripe_cut;
            let sun = ramp(colors, v);
            for x in first_col..last_col {
                let dx = x as f32 + 0.5 - stage.cx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= radius && !gap {
                    self.paint(x, y, self.cam, sun);
                } else if radius < dist && dist <= radius + 3.0 {
                    self.blend(x, y, self.cam, glow, (1.0 - (dist - radius) / 3.0) * 0.3);
                }
            }
        }
    }

    pub fn draw_mountains(&mut self, ridge: &[usize], color: Rgb, rim: Rgb, shade: Rgb) {
        let hz = self.stage.hz as isize;
        for (x, height) in ridge.iter().enumerate() {
            let top = hz - *height as isize;
            for y in top.max(0)..hz {
                let k = (hz - y) as f32 / (*height).max(1) as f32;
                let cell = if y == top {
                    mix(rim, color, ((1.0 - k) * 4.0).min(1.0))
                } else {
                    mix(color, shade, 1.0 - k)
                };
                self.paint(x as isize, y, self.cam, cell);
            }
        }
    }

    pub fn draw_horizon(&mut self, color: Rgb, pulsing: bool) {
        let pulse = if pulsing { self.pulse() } else { 0.5 };
        self.paint_row(self.stage.hz as isize, mix(color, WHITE, 0.25 * pulse));
    }

    fn lit_depths(&self, bottom: usize, speed: f32) -> Vec<bool> {
        let depth = self.stage.g as f32 * 5.0;
        let phase = (self.t * speed).rem_euclid(1.0);
        let mut lit = vec![false; bottom + 1];
        let mut last: Option<f32> = None;
        let mut n = 0;
        loop {
            let d = depth / (n as f32 + 1.0 - phase);
            n += 1;
            if d >= bottom as f32 {
                continue;
            }
            if last.is_some_and(|previous| previous - d < 2.2) {
                break;
            }
            lit[d.round_ties_even() as usize] = true;
            last = Some(d);
        }
        lit
    }

    pub fn draw_grid(&mut self, floor: &[Rgb], line_color: Rgb, glow: Rgb, speed: f32) {
        let stage = self.stage;
        if stage.g == 0 {
            return;
        }
        let g = stage.g as f32;
        let bottom = stage.g + self.cam as usize;
        let lit = self.lit_depths(bottom, speed);
        let pulse = self.pulse();
        let first = (self.cam - stage.hz as isize).max(1) as usize;
        for d in first..bottom {
            let mut base = floor[d.min(stage.g)];
            let glow_depth = g * 0.12;
            if (d as f32) < glow_depth {
                let strength = (0.2 + 0.15 * pulse) * (1.0 - d as f32 / glow_depth);
                base = mix(base, glow, strength);
            }
            let line = mix(base, line_color, 0.15 + 0.85 * (d as f32 / g).min(1.0));
            let y = (stage.hz + d) as isize;
            if lit[d] {
                self.paint_row(y, line);
                continue;
            }
            let spacing = d as f32 * stage.w as f32 / (9.0 * g);
            if spacing < 5.0 {
                self.paint_row(y, mix(base, line, 0.3));
                continue;
            }
            self.paint_row(y, base);
            self.draw_floor_lines(y, spacing, line);
        }
    }

    fn draw_floor_lines(&mut self, y: isize, spacing: f32, line: Rgb) {
        let cx = self.stage.cx;
        let reach = (cx / spacing) as isize + 1;
        for j in -reach..=reach {
            let x = (cx + j as f32 * spacing) as isize;
            if (0..self.stage.w as isize).contains(&x) {
                self.paint(x, y, self.cam, line);
            }
        }
    }

    pub fn draw_image(&mut self, sprite: &Sprite, layer: &ImageLayer) {
        let index = choose_frame(sprite.frames.len(), layer.fps, self.t);
        let Some(pixels) = sprite.frames.get(index) else {
            return;
        };
        let area = (self.stage.w as isize, self.canvas.h as isize);
        let size = (sprite.w as isize, sprite.h as isize);
        let (left, top) = anchored_origin(layer.anchor, area, size, layer.offset);
        let top = top - self.parallax_shift(layer.parallax);
        let columns = list_tile_origins(left, layer.scroll[0], self.t, size.0, area.0);
        let rows = list_tile_origins(top, layer.scroll[1], self.t, size.1, area.1);
        for row in &rows {
            for column in &columns {
                self.draw_pixels(sprite, pixels, (*column, *row), 1.0);
            }
        }
    }

    pub fn draw_title_image(&mut self, sprite: &Sprite, alphas: &[f32]) {
        let (Some(pixels), alpha) = (sprite.frames.first(), compute_mean_alpha(alphas)) else {
            return;
        };
        if alpha <= 0.0 {
            return;
        }
        let left = (self.stage.w as isize - sprite.w as isize) / 2;
        let top = ((self.stage.hz as f32 * 0.05) as isize).max(1) - ((1.0 - alpha) * 6.0) as isize;
        self.draw_pixels(sprite, pixels, (left, top - self.cam), alpha);
    }

    fn draw_pixels(
        &mut self,
        sprite: &Sprite,
        pixels: &[Rgba],
        origin: (isize, isize),
        opacity: f32,
    ) {
        let (width, height) = (sprite.w as isize, sprite.h as isize);
        let columns = (-origin.0).max(0)..(self.canvas.w as isize - origin.0).min(width);
        let rows = (-origin.1).max(0)..(self.canvas.h as isize - origin.1).min(height);
        for y in rows {
            for x in columns.clone() {
                let pixel = pixels[(y * width + x) as usize];
                if pixel.3 == 0 {
                    continue;
                }
                let coverage = f32::from(pixel.3) / 255.0 * opacity;
                let color = Rgb(pixel.0, pixel.1, pixel.2);
                self.canvas.blend(
                    (origin.0 + x) as usize,
                    (origin.1 + y) as usize,
                    color,
                    coverage,
                );
            }
        }
    }

    pub fn draw_title(&mut self, lines: &[&str], chrome: &[Rgb], shadow: Rgb, alphas: &[f32]) {
        let widest = lines
            .iter()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        let scale = self.fit_title_scale(widest);
        let line_height = GLYPH_HEIGHT * scale;
        let block_height = lines.len() * line_height + lines.len().saturating_sub(1) * 2 * scale;
        let top = (self.stage.hz as f32 * 0.05) as isize;
        let lowest_top = self.canvas.h as isize - block_height as isize - 1;
        let block_top = top.min(lowest_top).max(1);
        let mut index = 0;
        for (row, line) in lines.iter().enumerate() {
            let line_top = block_top + (row * (line_height + 2 * scale)) as isize;
            self.draw_title_line(line, line_top, scale, (chrome, shadow), (alphas, index));
            index += line.chars().count();
        }
    }

    fn fit_title_scale(&self, letters: usize) -> usize {
        let fits =
            title_width_for(letters, self.stage.scale) + 4 * self.stage.scale <= self.stage.w;
        match fits {
            true => self.stage.scale,
            false => 1,
        }
    }

    fn draw_title_line(
        &mut self,
        text: &str,
        line_top: isize,
        scale: usize,
        (chrome, shadow): (&[Rgb], Rgb),
        (alphas, first_index): (&[f32], usize),
    ) {
        let width = title_width(text, scale);
        let left = (self.stage.cx - width as f32 / 2.0) as isize;
        let sweep = left as f32 + ((self.t * 0.9) % 1.6 - 0.3) * width as f32;
        for (i, ch) in text.chars().enumerate() {
            let alpha = alphas.get(first_index + i).copied().unwrap_or(1.0).min(1.0);
            if alpha <= 0.0 {
                continue;
            }
            let gx = left + (i * GLYPH_PITCH * scale) as isize;
            let gy = line_top - ((1.0 - alpha) * 6.0) as isize;
            let points = glyph_points(ch, gx, gy, scale);
            for (x, y, _) in &points {
                self.blend(x + 1, y + 1, self.cam, shadow, alpha * 0.85);
            }
            for (x, y, v) in &points {
                let base = ramp(chrome, *v as f32 / (7 * scale - 1) as f32);
                let glint = 1.0 - (*x as f32 - sweep).abs() / (3 * scale) as f32;
                let color = if glint > 0.0 {
                    mix(base, WHITE, glint * 0.7)
                } else {
                    base
                };
                self.blend(*x, *y, self.cam, color, alpha);
            }
        }
    }
}

fn glyph_points(ch: char, gx: isize, gy: isize, scale: usize) -> Vec<(isize, isize, isize)> {
    let mut points = Vec::new();
    for (fy, line) in glyph(ch).iter().enumerate() {
        for (fx, cell) in line.chars().enumerate().take(GLYPH_WIDTH) {
            if cell != '#' {
                continue;
            }
            for ay in 0..scale {
                for ax in 0..scale {
                    let v = (fy * scale + ay) as isize;
                    points.push((gx + (fx * scale + ax) as isize, gy + v, v));
                }
            }
        }
    }
    points
}
