use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

use super::{MAX_DIMENSION, Rgba, Sprite};

const MAX_FRAMES: u32 = 64;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn extract_file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn explain_file_size(name: &str, size: u64) -> String {
    format!(
        "{name} is {:.1} MB, the limit is 8 MB. Make it smaller in your editor.",
        size as f64 / (1024.0 * 1024.0)
    )
}

pub fn read_png_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let name = extract_file_name(path);
    let unreadable = |error: std::io::Error| format!("{name} could not be read: {error}");
    let metadata = fs::metadata(path).map_err(unreadable)?;
    if !metadata.is_file() {
        return Err(format!("{name} is not a regular file"));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(explain_file_size(&name, metadata.len()));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(unreadable)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    match bytes.len() as u64 > MAX_FILE_BYTES {
        true => Err(explain_file_size(&name, bytes.len() as u64)),
        false => Ok(bytes),
    }
}

fn explain_png_error(name: &str, error: png::DecodingError) -> String {
    format!("{name} is not a PNG file the launcher can read ({error})")
}

pub(super) fn read_png_size(name: &str, bytes: &[u8]) -> Result<(usize, usize), String> {
    let reader = Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|error| explain_png_error(name, error))?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(format!(
            "{name} is {w}x{h}, the limit is {MAX_DIMENSION}x{MAX_DIMENSION}. Resize it in your editor."
        ));
    }
    Ok((w, h))
}

pub(super) fn check_frames(name: &str, w: usize, frames: u32) -> Result<(), String> {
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
        .map_err(|error| explain_png_error(name, error))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{name} is too large to decode"))?;
    let mut buffer = vec![0; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| explain_png_error(name, error))?;
    let (color, _) = reader.output_color_type();
    expand_to_rgba(&buffer[..info.buffer_size()], color)
        .ok_or_else(|| format!("{name} uses a PNG color layout the launcher cannot read"))
}

pub(super) fn decode_sprite(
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
    let name = extract_file_name(path);
    let bytes = read_png_bytes(path)?;
    load_sprite_bytes(&name, &bytes, frames)
}

pub fn load_sprite_bytes(name: &str, bytes: &[u8], frames: u32) -> Result<Sprite, String> {
    let (w, h) = read_png_size(name, bytes)?;
    check_frames(name, w, frames)?;
    decode_sprite(name, bytes, w, h, frames)
}

fn average_block(block: &[Rgba]) -> Rgba {
    let mut sums = [0u32; 4];
    for Rgba(r, g, b, alpha) in block {
        let weight = u32::from(*alpha);
        sums[0] += u32::from(*r) * weight;
        sums[1] += u32::from(*g) * weight;
        sums[2] += u32::from(*b) * weight;
        sums[3] += weight;
    }
    let average = |sum: u32| (sum / sums[3].max(1)) as u8;
    Rgba(
        average(sums[0]),
        average(sums[1]),
        average(sums[2]),
        (sums[3] / block.len() as u32) as u8,
    )
}

pub fn load_small_picture(name: &str, bytes: &[u8], widest: usize) -> Result<Sprite, String> {
    let (full_w, full_h) = read_png_size(name, bytes)?;
    let step = full_w.div_ceil(widest);
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|error| explain_png_error(name, error))?;
    if step < 2 || full_h < step || reader.info().interlaced {
        return load_sprite_bytes(name, bytes, 1);
    }
    let (color, _) = reader.output_color_type();
    let damaged = || format!("{name} has damaged image data");
    let (w, h) = (full_w / step, full_h / step);
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h * step {
        let row = reader
            .next_row()
            .map_err(|error| explain_png_error(name, error))?
            .ok_or_else(damaged)?;
        if y % step != step / 2 {
            continue;
        }
        let row = expand_to_rgba(row.data(), color).ok_or_else(damaged)?;
        pixels.extend(row.chunks_exact(step).map(average_block));
    }
    Ok(Sprite {
        w,
        h,
        frames: vec![pixels],
    })
}
