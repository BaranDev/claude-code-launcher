use std::fs::File;
use std::path::Path;

use claude_launcher::canvas::Canvas;
use claude_launcher::color::{Rgb, mix};
use claude_launcher::features::intro::intro_frame;
use claude_launcher::scene::{ImageSet, Scene};
use claude_launcher::skin::{builtin_skin, load_builtin_skin};
use claude_launcher::term::ColorMode;
use fontdue::{Font, FontSettings};

const COLUMNS: usize = 112;
const ROWS: usize = 32;
const CELL_WIDTH: usize = 10;
const CELL_HEIGHT: usize = 20;
const FPS: usize = 12;
const FONT_SIZE: f32 = 16.0;
const INTRO_SECONDS: f32 = 4.6;
const CLOSE_SECONDS: f32 = 0.9;

struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize) -> Picture {
        Picture {
            width,
            height,
            rgb: vec![0; width * height * 3],
        }
    }

    fn put(&mut self, x: usize, y: usize, color: Rgb) {
        let start = (y * self.width + x) * 3;
        self.rgb[start..start + 3].copy_from_slice(&[color.0, color.1, color.2]);
    }

    fn get(&self, x: usize, y: usize) -> Rgb {
        let start = (y * self.width + x) * 3;
        Rgb(self.rgb[start], self.rgb[start + 1], self.rgb[start + 2])
    }
}

fn load_font() -> Font {
    let font_paths = [
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ];
    let path = font_paths
        .iter()
        .find(|path| Path::new(path).exists())
        .expect("no monospace font found");
    let bytes = std::fs::read(path).expect("cannot read the font");
    Font::from_bytes(bytes, FontSettings::default()).expect("cannot parse the font")
}

fn paint_pixels(picture: &mut Picture, canvas: &Canvas) {
    for y in 0..canvas.h {
        for x in 0..canvas.w {
            let color = canvas.get(x, y);
            fill_block(
                picture,
                x * CELL_WIDTH,
                y * CELL_HEIGHT / 2,
                CELL_WIDTH,
                CELL_HEIGHT / 2,
                color,
            );
        }
    }
}

fn fill_block(
    picture: &mut Picture,
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    color: Rgb,
) {
    for y in top..top + height {
        for x in left..left + width {
            picture.put(x, y, color);
        }
    }
}

fn draw_glyph(
    picture: &mut Picture,
    font: &Font,
    glyph: char,
    left: usize,
    top: usize,
    color: Rgb,
) {
    if font.lookup_glyph_index(glyph) == 0 {
        return;
    }
    let ascent = font
        .horizontal_line_metrics(FONT_SIZE)
        .map_or(FONT_SIZE, |metrics| metrics.ascent);
    let (metrics, coverage) = font.rasterize(glyph, FONT_SIZE);
    let baseline = top as i32 + ascent.round() as i32;
    for row in 0..metrics.height {
        for column in 0..metrics.width {
            let x = left as i32 + metrics.xmin + column as i32;
            let y = baseline - metrics.ymin - metrics.height as i32 + row as i32;
            if x < 0 || y < 0 || x as usize >= picture.width || y as usize >= picture.height {
                continue;
            }
            let alpha = coverage[row * metrics.width + column] as f32 / 255.0;
            let blended = mix(picture.get(x as usize, y as usize), color, alpha);
            picture.put(x as usize, y as usize, blended);
        }
    }
}

fn paint_overlay(picture: &mut Picture, canvas: &Canvas, font: &Font) {
    for row in 0..canvas.h / 2 {
        for column in 0..canvas.w {
            let Some((text, color)) = canvas.overlay_at(row, column) else {
                continue;
            };
            let (left, top) = (column * CELL_WIDTH, row * CELL_HEIGHT);
            let backdrop = mix(
                canvas.get(column, 2 * row),
                canvas.get(column, 2 * row + 1),
                0.5,
            );
            fill_block(
                picture,
                left,
                top,
                CELL_WIDTH,
                CELL_HEIGHT,
                mix(backdrop, Rgb(0, 0, 0), 0.5),
            );
            for glyph in text.chars() {
                draw_glyph(picture, font, glyph, left, top, color);
            }
        }
    }
}

fn render_picture(canvas: &Canvas, font: &Font) -> Picture {
    let mut picture = Picture::new(COLUMNS * CELL_WIDTH, ROWS * CELL_HEIGHT);
    paint_pixels(&mut picture, canvas);
    paint_overlay(&mut picture, canvas, font);
    picture
}

fn main() {
    let skin = match std::env::args().nth(2) {
        Some(name) => {
            load_builtin_skin(&name)
                .expect("no built-in skin with that name")
                .expect("the built-in skin did not load")
                .0
        }
        None => builtin_skin(),
    };
    let cache = tempfile::tempdir().expect("cannot make a cache folder");
    let (images, _) = ImageSet::load(&skin, ColorMode::TrueColor, COLUMNS, ROWS, cache.path());
    let scene = Scene::new(&skin, COLUMNS, ROWS);
    let font = load_font();
    let intro_count = (INTRO_SECONDS * FPS as f32) as usize;
    let close_count = (CLOSE_SECONDS * FPS as f32) as usize;
    let steps = (0..intro_count)
        .map(|index| (index as f32 / FPS as f32, 0.0))
        .chain((0..close_count).map(|index| {
            let seconds = index as f32 / FPS as f32;
            (INTRO_SECONDS + seconds, seconds / CLOSE_SECONDS)
        }));

    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/demo.gif".to_string());
    let file = File::create(&path).expect("cannot create the output file");
    let mut encoder = gif::Encoder::new(
        file,
        (COLUMNS * CELL_WIDTH) as u16,
        (ROWS * CELL_HEIGHT) as u16,
        &[],
    )
    .expect("cannot start the GIF");
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .expect("cannot set looping");
    for (seconds, closing) in steps {
        let canvas = intro_frame(
            &scene,
            &skin,
            &images,
            seconds,
            closing,
            "good evening, Ada",
            "◆ 42 chats ready",
            COLUMNS,
        );
        let picture = render_picture(&canvas, &font);
        let mut frame = gif::Frame::from_rgb_speed(
            picture.width as u16,
            picture.height as u16,
            &picture.rgb,
            10,
        );
        frame.delay = (100 / FPS) as u16;
        encoder.write_frame(&frame).expect("cannot write a frame");
    }
    drop(encoder);
    let size = std::fs::metadata(&path).map_or(0, |meta| meta.len());
    println!("{path} {} KB", size / 1024);
}
