use png::{BitDepth, ColorType, Encoder};

pub fn encode_png(w: u32, h: u32, color: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, w, h);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    bytes
}

pub fn encode_rgba(w: u32, h: u32, data: &[u8]) -> Vec<u8> {
    encode_png(w, h, ColorType::Rgba, BitDepth::Eight, data)
}

pub fn encode_blank(w: u32, h: u32) -> Vec<u8> {
    let row_bytes = (w as usize).div_ceil(8);
    encode_png(
        w,
        h,
        ColorType::Grayscale,
        BitDepth::One,
        &vec![0; row_bytes * h as usize],
    )
}

pub fn encode_solid(w: u32, h: u32, pixel: [u8; 4]) -> Vec<u8> {
    let data: Vec<u8> = (0..w * h).flat_map(|_| pixel).collect();
    encode_rgba(w, h, &data)
}
