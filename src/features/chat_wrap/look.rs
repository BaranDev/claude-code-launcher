use std::time::{Duration, Instant};

use crate::color::{Rgb, mix};
use crate::setup::profile::derive_scheme;
use crate::skin::image::load_sprite_bytes;
use crate::skin::terminal_pictures::find_picture_problem;
use crate::skin::{Rgba, Skin, Sprite, TerminalScheme};

#[derive(Clone, Debug)]
pub struct ChatLook {
    pub base: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub palette: [Rgb; 16],
    pub opacity: f32,
    pub picture: Option<Sprite>,
}

pub fn build_chat_look(skin: &Skin) -> ChatLook {
    let scheme = skin
        .terminal
        .scheme
        .clone()
        .unwrap_or_else(|| derive_scheme(&skin.colors));
    ChatLook {
        base: scheme.background,
        foreground: scheme.foreground,
        cursor: scheme.cursor,
        palette: list_palette(&scheme),
        opacity: skin.terminal.background_opacity,
        picture: load_picture(skin),
    }
}

fn list_palette(scheme: &TerminalScheme) -> [Rgb; 16] {
    [
        scheme.black,
        scheme.red,
        scheme.green,
        scheme.yellow,
        scheme.blue,
        scheme.purple,
        scheme.cyan,
        scheme.white,
        scheme.bright_black,
        scheme.bright_red,
        scheme.bright_green,
        scheme.bright_yellow,
        scheme.bright_blue,
        scheme.bright_purple,
        scheme.bright_cyan,
        scheme.bright_white,
    ]
}

fn load_picture(skin: &Skin) -> Option<Sprite> {
    let file = skin.terminal.background.as_ref()?;
    let bytes = find_picture_problem(skin, file).ok()?;
    load_sprite_bytes(file, &bytes, 1).ok()
}

pub fn build_backdrop(look: &ChatLook, cols: u16, rows: u16) -> Vec<Rgb> {
    let cols = usize::from(cols);
    let rows = usize::from(rows);
    let Some(picture) = look.picture.as_ref().filter(|sprite| has_pixels(sprite)) else {
        return vec![look.base; cols * rows];
    };
    (0..rows)
        .flat_map(|row| (0..cols).map(move |col| (col, row)))
        .map(|(col, row)| {
            let average = average_cell(picture, look.base, (cols, rows), (col, row));
            mix(look.base, average, look.opacity)
        })
        .collect()
}

pub fn find_edge_color(backdrop: &[Rgb], cols: u16, rows: u16) -> Rgb {
    let cols = usize::from(cols);
    let rows = usize::from(rows);
    let edge: Vec<Rgb> = backdrop
        .iter()
        .enumerate()
        .filter(|(index, _)| is_border_cell(index % cols.max(1), index / cols.max(1), cols, rows))
        .map(|(_, color)| *color)
        .collect();
    let count = edge.len().max(1) as u64;
    let average_channel = |channel: fn(&Rgb) -> u8| -> u8 {
        (edge
            .iter()
            .map(|color| u64::from(channel(color)))
            .sum::<u64>()
            / count) as u8
    };
    Rgb(
        average_channel(|color| color.0),
        average_channel(|color| color.1),
        average_channel(|color| color.2),
    )
}

pub const EDGE_REPEAT: Duration = Duration::from_secs(5);

pub fn is_due(deadline: &mut Instant, interval: Duration) -> bool {
    if Instant::now() < *deadline {
        return false;
    }
    *deadline = Instant::now() + interval;
    true
}

pub fn build_padding_sequence(backdrop: &[Rgb], cols: u16, rows: u16) -> String {
    let Rgb(r, g, b) = find_edge_color(backdrop, cols, rows);
    format!("\x1b]11;rgb:{r:02x}/{g:02x}/{b:02x}\x1b\\")
}

fn is_border_cell(col: usize, row: usize, cols: usize, rows: usize) -> bool {
    col == 0 || row == 0 || col + 1 == cols || row + 1 == rows
}

fn has_pixels(sprite: &Sprite) -> bool {
    sprite.w > 0 && sprite.h > 0 && !sprite.frames.is_empty()
}

fn average_cell(picture: &Sprite, base: Rgb, grid: (usize, usize), cell: (usize, usize)) -> Rgb {
    let (x_range, y_range) = locate_cell_block(picture, grid, cell);
    let pixels = &picture.frames[0];
    let mut sums = [0u64; 3];
    for y in y_range.clone() {
        for x in x_range.clone() {
            let Rgb(r, g, b) = flatten_pixel(pixels[y * picture.w + x], base);
            sums[0] += u64::from(r);
            sums[1] += u64::from(g);
            sums[2] += u64::from(b);
        }
    }
    let count = (x_range.len() * y_range.len()) as u64;
    Rgb(
        (sums[0] / count) as u8,
        (sums[1] / count) as u8,
        (sums[2] / count) as u8,
    )
}

fn flatten_pixel(pixel: Rgba, base: Rgb) -> Rgb {
    let Rgba(r, g, b, alpha) = pixel;
    mix(base, Rgb(r, g, b), f32::from(alpha) / 255.0)
}

fn locate_cell_block(
    picture: &Sprite,
    grid: (usize, usize),
    cell: (usize, usize),
) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let (cols, rows) = grid;
    let virtual_rows = rows * 2;
    let scale = (cols as f64 / picture.w as f64).max(virtual_rows as f64 / picture.h as f64);
    let visible_w = cols as f64 / scale;
    let visible_h = virtual_rows as f64 / scale;
    let origin_x = (picture.w as f64 - visible_w) / 2.0;
    let origin_y = (picture.h as f64 - visible_h) / 2.0;
    let x_range = clamp_span(origin_x, visible_w, cols, cell.0, picture.w);
    let y_range = clamp_span(origin_y, visible_h, rows, cell.1, picture.h);
    (x_range, y_range)
}

fn clamp_span(
    origin: f64,
    visible: f64,
    cells: usize,
    index: usize,
    limit: usize,
) -> std::ops::Range<usize> {
    let step = visible / cells as f64;
    let start = ((origin + step * index as f64).floor().max(0.0) as usize).min(limit - 1);
    let end = ((origin + step * (index + 1) as f64).ceil() as usize).clamp(start + 1, limit);
    start..end
}
