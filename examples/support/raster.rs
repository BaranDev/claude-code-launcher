use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use claude_launcher::color::{Rgb, mix};
use claude_launcher::features::chat_wrap::look::{ChatLook, build_backdrop};
use claude_launcher::features::chat_wrap::render::{Frame, paint_frame};
use claude_launcher::features::chat_wrap::screen::ChatScreen;
use fontdue::{Font, FontSettings};

const CELL_WIDTH: usize = 10;
pub const CELL_HEIGHT: usize = 20;
const FONT_SIZE: f32 = 16.0;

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

    fn fill(&mut self, left: usize, top: usize, height: usize, color: Rgb) {
        for y in top..top + height {
            for x in left..left + CELL_WIDTH {
                self.put(x, y, color);
            }
        }
    }
}

pub struct Fonts {
    primary: Font,
    fallback: Font,
}

impl Fonts {
    fn font_for(&self, glyph: char) -> &Font {
        match self.primary.lookup_glyph_index(glyph) {
            0 => &self.fallback,
            _ => &self.primary,
        }
    }
}

fn read_font(paths: &[&str]) -> Font {
    let bytes = paths
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("no font found");
    Font::from_bytes(bytes, FontSettings::default()).expect("cannot parse the font")
}

pub fn load_fonts() -> Fonts {
    Fonts {
        primary: read_font(&[
            "C:\\Windows\\Fonts\\CascadiaMono.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ]),
        fallback: read_font(&[
            "C:\\Windows\\Fonts\\seguisym.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]),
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
    let baseline = top as i32 + ascent.round() as i32 + 1;
    for row in 0..metrics.height {
        for column in 0..metrics.width {
            let x = left as i32 + metrics.xmin + column as i32;
            let y = baseline - metrics.ymin - metrics.height as i32 + row as i32;
            let is_outside =
                x < 0 || y < 0 || x as usize >= picture.width || y as usize >= picture.height;
            if is_outside {
                continue;
            }
            let alpha = f32::from(coverage[row * metrics.width + column]) / 255.0;
            let blended = mix(picture.get(x as usize, y as usize), color, alpha);
            picture.put(x as usize, y as usize, blended);
        }
    }
}

fn draw_cell(
    picture: &mut Picture,
    fonts: &Fonts,
    text: &str,
    fg: Rgb,
    bg: Rgb,
    at: (usize, usize),
) {
    let (left, top) = at;
    let half = CELL_HEIGHT / 2;
    match text {
        "▀" => {
            picture.fill(left, top, half, fg);
            picture.fill(left, top + half, half, bg);
        }
        "▄" => {
            picture.fill(left, top, half, bg);
            picture.fill(left, top + half, half, fg);
        }
        "█" => picture.fill(left, top, CELL_HEIGHT, fg),
        _ => {
            picture.fill(left, top, CELL_HEIGHT, bg);
            for glyph in text.chars() {
                draw_glyph(picture, fonts.font_for(glyph), glyph, left, top, fg);
            }
        }
    }
}

fn rasterize(frame: &Frame, fonts: &Fonts) -> Picture {
    let columns = usize::from(frame.cols);
    let mut picture = Picture::new(columns * CELL_WIDTH, usize::from(frame.rows) * CELL_HEIGHT);
    for (index, cell) in frame.cells.iter().enumerate() {
        let at = (
            (index % columns) * CELL_WIDTH,
            (index / columns) * CELL_HEIGHT,
        );
        let mut text = String::new();
        cell.text.push_onto(&mut text);
        draw_cell(&mut picture, fonts, &text, cell.fg, cell.bg, at);
    }
    picture
}

pub fn save_frame(frame: &Frame, fonts: &Fonts, path: &Path) {
    let picture = rasterize(frame, fonts);
    let file = BufWriter::new(File::create(path).expect("cannot create the output file"));
    let mut encoder = png::Encoder::new(file, picture.width as u32, picture.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("cannot write the PNG header");
    writer
        .write_image_data(&picture.rgb)
        .expect("cannot write the PNG data");
    let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
    println!("{} {} KB", path.display(), size / 1024);
}

pub fn paint_bytes(bytes: &[u8], look: &ChatLook, columns: u16, rows: u16) -> Frame {
    let mut screen = ChatScreen::new(columns, rows);
    screen.feed(bytes);
    paint_frame(&screen, look, &build_backdrop(look, columns, rows))
}
