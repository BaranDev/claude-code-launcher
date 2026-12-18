use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const HORIZON: usize = HEIGHT * 62 / 100;
const SUN_CENTER_X: usize = WIDTH / 2;
const SUN_CENTER_Y: usize = HORIZON - 30;
const SUN_RADIUS: usize = 230;
const ICON_SIZE: usize = 256;

type Color = [f32; 3];

struct Rng(u64);

impl Rng {
    fn next_unit(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next_unit() * limit as f32) as usize
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next_unit()
    }
}

fn lerp(from: Color, to: Color, amount: f32) -> Color {
    [
        from[0] + (to[0] - from[0]) * amount,
        from[1] + (to[1] - from[1]) * amount,
        from[2] + (to[2] - from[2]) * amount,
    ]
}

struct Picture {
    pixels: Vec<Color>,
}

impl Picture {
    fn new(fill: Color) -> Picture {
        Picture {
            pixels: vec![fill; WIDTH * HEIGHT],
        }
    }

    fn fill_row(&mut self, y: usize, color: Color) {
        self.pixels[y * WIDTH..(y + 1) * WIDTH].fill(color);
    }

    fn blend(&mut self, x: usize, y: usize, color: Color, amount: f32) {
        if x >= WIDTH || y >= HEIGHT {
            return;
        }
        let index = y * WIDTH + x;
        self.pixels[index] = lerp(self.pixels[index], color, amount);
    }

    fn blend_mask(&mut self, mask: &[f32], color_at: impl Fn(usize, usize) -> Color) {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let amount = mask[y * WIDTH + x];
                if amount > 0.0 {
                    self.blend(x, y, color_at(x, y), amount);
                }
            }
        }
    }

    fn write_png(&self, path: &Path) {
        let bytes: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|color| color.map(|channel| channel.round().clamp(0.0, 255.0) as u8))
            .collect();
        write_png_file(path, WIDTH, HEIGHT, png::ColorType::Rgb, &bytes);
    }
}

fn write_png_file(path: &Path, width: usize, height: usize, kind: png::ColorType, bytes: &[u8]) {
    let file = BufWriter::new(File::create(path).expect("cannot create the output file"));
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(kind);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("cannot write the PNG header");
    writer
        .write_image_data(bytes)
        .expect("cannot write the PNG data");
}

fn blur_pass(
    source: &[f32],
    length: usize,
    lines: usize,
    stride: usize,
    line_stride: usize,
    radius: usize,
) -> Vec<f32> {
    let mut output = vec![0.0; source.len()];
    let window = (2 * radius + 1) as f32;
    for line in 0..lines {
        let base = line * line_stride;
        let at = |position: isize| -> f32 {
            if position < 0 || position >= length as isize {
                return 0.0;
            }
            source[base + position as usize * stride]
        };
        let mut sum: f32 = (-(radius as isize)..=radius as isize).map(at).sum();
        for position in 0..length {
            output[base + position * stride] = sum / window;
            sum += at((position + radius + 1) as isize) - at(position as isize - radius as isize);
        }
    }
    output
}

fn blur_mask(mask: &[f32], sigma: f32) -> Vec<f32> {
    let radius = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0)
        .round()
        .max(1.0) as usize;
    let mut current = mask.to_vec();
    for _ in 0..3 {
        current = blur_pass(&current, WIDTH, HEIGHT, 1, WIDTH, radius);
        current = blur_pass(&current, HEIGHT, WIDTH, WIDTH, 1, radius);
    }
    current
}

fn paint_sky(picture: &mut Picture) {
    for y in 0..HORIZON {
        let color = lerp(
            [14.0, 11.0, 26.0],
            [46.0, 22.0, 62.0],
            y as f32 / HORIZON as f32,
        );
        picture.fill_row(y, color);
    }
}

fn paint_stars(picture: &mut Picture) {
    let mut rng = Rng(7);
    let colors: [Color; 3] = [
        [54.0, 249.0, 246.0],
        [255.0, 126.0, 219.0],
        [232.0, 227.0, 245.0],
    ];
    for _ in 0..140 {
        let x = rng.below(WIDTH);
        let y = rng.below(HORIZON * 8 / 10);
        let color = colors[rng.below(colors.len())];
        let amount = rng.between(0.3, 0.9);
        picture.blend(x, y, color, amount);
    }
}

fn build_sun_mask() -> Vec<f32> {
    let mut mask = vec![0.0; WIDTH * HEIGHT];
    for y in SUN_CENTER_Y - SUN_RADIUS..=SUN_CENTER_Y + SUN_RADIUS {
        let dy = y as f32 - SUN_CENTER_Y as f32;
        let half = ((SUN_RADIUS * SUN_RADIUS) as f32 - dy * dy).max(0.0).sqrt();
        let left = (SUN_CENTER_X as f32 - half).round() as usize;
        let right = (SUN_CENTER_X as f32 + half).round() as usize;
        mask[y * WIDTH + left..=y * WIDTH + right].fill(1.0);
    }
    for stripe in 0..7 {
        let top = SUN_CENTER_Y - 20 + stripe * 26;
        for y in top..=top + 4 + stripe * 2 {
            mask[y * WIDTH..(y + 1) * WIDTH].fill(0.0);
        }
    }
    mask[HORIZON * WIDTH..].fill(0.0);
    mask
}

fn paint_sun(picture: &mut Picture) {
    let mask = build_sun_mask();
    let glow: Vec<f32> = blur_mask(&mask, 60.0)
        .iter()
        .map(|value| value * 0.55)
        .collect();
    picture.blend_mask(&glow, |_, _| [255.0, 42.0, 109.0]);
    picture.blend_mask(&mask, |_, y| {
        let along = (y as f32 - (SUN_CENTER_Y - SUN_RADIUS) as f32) / (2 * SUN_RADIUS) as f32;
        lerp([254.0, 222.0, 93.0], [255.0, 42.0, 109.0], along)
    });
}

fn paint_floor(picture: &mut Picture) {
    for y in HORIZON..HEIGHT {
        let along = (y - HORIZON) as f32 / (HEIGHT - HORIZON) as f32;
        picture.fill_row(y, lerp([30.0, 14.0, 44.0], [12.0, 9.0, 22.0], along));
    }
}

struct Grid {
    mask: Vec<f32>,
    colors: Vec<Color>,
}

impl Grid {
    fn mark(&mut self, x: isize, y: isize, color: Color) {
        if x < 0 || y < 0 || x >= WIDTH as isize || y >= HEIGHT as isize {
            return;
        }
        let index = y as usize * WIDTH + x as usize;
        self.mask[index] = 200.0 / 255.0;
        self.colors[index] = color;
    }

    fn draw_diagonal(&mut self, from: (f32, f32), to: (f32, f32), color: Color) {
        let steps = (to.1 - from.1).abs() as usize * 2;
        for step in 0..=steps {
            let amount = step as f32 / steps as f32;
            let x = from.0 + (to.0 - from.0) * amount;
            let y = from.1 + (to.1 - from.1) * amount;
            self.mark(x.round() as isize, y.round() as isize, color);
            self.mark(x.round() as isize + 1, y.round() as isize, color);
        }
    }

    fn draw_horizontal(&mut self, y: usize, color: Color) {
        for x in 0..WIDTH {
            self.mark(x as isize, y as isize, color);
            self.mark(x as isize, y as isize + 1, color);
        }
    }
}

fn paint_grid(picture: &mut Picture) {
    let mut grid = Grid {
        mask: vec![0.0; WIDTH * HEIGHT],
        colors: vec![[0.0; 3]; WIDTH * HEIGHT],
    };
    for line in -30i32..=30 {
        let from = ((SUN_CENTER_X as i32 + line * 18) as f32, HORIZON as f32);
        let to = ((SUN_CENTER_X as i32 + line * 260) as f32, HEIGHT as f32);
        grid.draw_diagonal(from, to, [185.0, 103.0, 255.0]);
    }
    for step in 1..22 {
        let along = (step as f32 / 21.0).powf(2.2);
        let y = HORIZON + ((HEIGHT - HORIZON) as f32 * along) as usize;
        grid.draw_horizontal(y, [255.0, 42.0, 109.0]);
    }
    let softened = blur_mask(&grid.mask, 1.0);
    picture.blend_mask(&softened, |x, y| grid.colors[y * WIDTH + x]);
}

fn paint_horizon_line(picture: &mut Picture) {
    for y in HORIZON - 1..=HORIZON + 1 {
        picture.fill_row(y, [54.0, 249.0, 246.0]);
    }
}

fn make_background(folder: &Path) {
    let mut picture = Picture::new([20.0, 16.0, 34.0]);
    paint_sky(&mut picture);
    paint_stars(&mut picture);
    paint_sun(&mut picture);
    paint_floor(&mut picture);
    paint_grid(&mut picture);
    paint_horizon_line(&mut picture);
    picture.write_png(&folder.join("bg.png"));
}

fn rounded_box_distance(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let dx = (x - ICON_SIZE as f32 / 2.0).abs() - (half - radius);
    let dy = (y - ICON_SIZE as f32 / 2.0).abs() - (half - radius);
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - radius
}

fn segment_distance(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let (vx, vy) = (to.0 - from.0, to.1 - from.1);
    let (px, py) = (point.0 - from.0, point.1 - from.1);
    let along = ((px * vx + py * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    ((px - vx * along).powi(2) + (py - vy * along).powi(2)).sqrt()
}

fn coverage(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn over(pixel: &mut [f32; 4], color: Color, alpha: f32) {
    let out_alpha = alpha + pixel[3] * (1.0 - alpha);
    if out_alpha <= 0.0 {
        return;
    }
    for channel in 0..3 {
        pixel[channel] =
            (color[channel] * alpha + pixel[channel] * pixel[3] * (1.0 - alpha)) / out_alpha;
    }
    pixel[3] = out_alpha;
}

fn make_icon(folder: &Path) {
    let mut bytes = Vec::with_capacity(ICON_SIZE * ICON_SIZE * 4);
    for row in 0..ICON_SIZE {
        for column in 0..ICON_SIZE {
            let point = (column as f32 + 0.5, row as f32 + 0.5);
            let mut pixel = [0.0, 0.0, 0.0, 0.0];
            let outer = rounded_box_distance(point.0, point.1, 120.0, 48.0);
            over(&mut pixel, [255.0, 42.0, 109.0], coverage(outer));
            over(&mut pixel, [26.0, 21.0, 40.0], coverage(outer + 10.0));
            let chevron = segment_distance(point, (70.0, 80.0), (128.0, 128.0))
                .min(segment_distance(point, (128.0, 128.0), (70.0, 176.0)));
            over(&mut pixel, [54.0, 249.0, 246.0], coverage(chevron - 11.0));
            let underscore = segment_distance(point, (140.0, 180.0), (196.0, 180.0));
            let flat_end = (point.0 - 168.0).abs() - 28.0;
            let bar = (underscore - 11.0).max(flat_end);
            over(&mut pixel, [255.0, 126.0, 219.0], coverage(bar));
            bytes.extend_from_slice(&[
                pixel[0].round() as u8,
                pixel[1].round() as u8,
                pixel[2].round() as u8,
                (pixel[3] * 255.0).round() as u8,
            ]);
        }
    }
    write_png_file(
        &folder.join("icon.png"),
        ICON_SIZE,
        ICON_SIZE,
        png::ColorType::Rgba,
        &bytes,
    );
}

fn main() {
    let folder = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "assets".to_string());
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).expect("cannot create the output folder");
    make_background(folder);
    make_icon(folder);
    println!("wrote bg.png and icon.png to {}", folder.display());
}
