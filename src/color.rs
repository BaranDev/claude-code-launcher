use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Rgb, D::Error> {
        let text = String::deserialize(deserializer)?;
        Rgb::from_hex(&text).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "`{text}` is not a color, write it like \"#FF2A6D\""
            ))
        })
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2))
    }
}

impl Rgb {
    pub fn from_hex(text: &str) -> Option<Rgb> {
        let digits = text.strip_prefix('#')?.as_bytes();
        if digits.len() != 6 || !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let channel = |start: usize| {
            let pair = std::str::from_utf8(&digits[start..start + 2]).ok()?;
            u8::from_str_radix(pair, 16).ok()
        };
        Some(Rgb(channel(0)?, channel(2)?, channel(4)?))
    }
}

pub const ANSI16: [Rgb; 16] = [
    Rgb(0, 0, 0),
    Rgb(205, 0, 0),
    Rgb(0, 205, 0),
    Rgb(205, 205, 0),
    Rgb(0, 0, 238),
    Rgb(205, 0, 205),
    Rgb(0, 205, 205),
    Rgb(229, 229, 229),
    Rgb(127, 127, 127),
    Rgb(255, 0, 0),
    Rgb(0, 255, 0),
    Rgb(255, 255, 0),
    Rgb(92, 92, 255),
    Rgb(255, 0, 255),
    Rgb(0, 255, 255),
    Rgb(255, 255, 255),
];

pub fn palette_entry(index: u8) -> Rgb {
    if index >= 232 {
        let level = 8 + 10 * (index - 232);
        return Rgb(level, level, level);
    }
    let levels = [0, 95, 135, 175, 215, 255];
    let cube = usize::from(index - 16);
    Rgb(levels[cube / 36], levels[cube / 6 % 6], levels[cube % 6])
}

pub fn is_light(Rgb(red, green, blue): Rgb) -> bool {
    299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue) > 128_000
}

pub fn is_gray(Rgb(red, green, blue): Rgb) -> bool {
    red.max(green).max(blue) - red.min(green).min(blue) <= 5
}

pub fn redmean(a: Rgb, b: Rgb) -> f32 {
    let mean_red = (f32::from(a.0) + f32::from(b.0)) / 2.0;
    let red = f32::from(a.0) - f32::from(b.0);
    let green = f32::from(a.1) - f32::from(b.1);
    let blue = f32::from(a.2) - f32::from(b.2);
    (2.0 + mean_red / 256.0) * red * red
        + 4.0 * green * green
        + (3.0 - mean_red / 256.0) * blue * blue
}

fn cube_axis(value: u8) -> u8 {
    match value {
        0..=47 => 0,
        48..=114 => 1,
        _ => (value - 35) / 40,
    }
}

pub fn xterm256(c: Rgb) -> u8 {
    let cube = 36 * cube_axis(c.0) + 6 * cube_axis(c.1) + cube_axis(c.2);
    let average = (u16::from(c.0) + u16::from(c.1) + u16::from(c.2)) / 3;
    let gray = (average.saturating_sub(3) / 10).min(23) as u8;
    let cube_index = 16 + cube;
    let gray_index = 232 + gray;
    if redmean(c, palette_entry(cube_index)) <= redmean(c, palette_entry(gray_index)) {
        cube_index
    } else {
        gray_index
    }
}

pub fn ansi16(c: Rgb) -> u8 {
    let mut best_index = 0;
    let mut best_distance = f32::MAX;
    for (index, candidate) in ANSI16.iter().enumerate() {
        let distance = redmean(c, *candidate);
        if distance < best_distance {
            best_distance = distance;
            best_index = index;
        }
    }
    best_index as u8
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let blend = |from: u8, to: u8| {
        let from = f64::from(from);
        (from + (f64::from(to) - from) * f64::from(t)) as u8
    };
    Rgb(blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
}

pub fn ramp(stops: &[Rgb], t: f32) -> Rgb {
    if stops.len() < 2 {
        return stops.first().copied().unwrap_or(Rgb(0, 0, 0));
    }
    let position = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let index = (position as usize).min(stops.len() - 2);
    mix(stops[index], stops[index + 1], position - index as f32)
}

pub fn ease_out(x: f32) -> f32 {
    let remaining = 1.0 - x.clamp(0.0, 1.0);
    1.0 - remaining * remaining * remaining
}

pub fn average_edges(pixels: &[Rgb], cols: usize) -> Rgb {
    let rows = pixels.len() / cols.max(1);
    let is_edge =
        |col: usize, row: usize| col == 0 || row == 0 || col + 1 == cols || row + 1 == rows;
    let mut sums = [0u64; 3];
    let mut count = 0;
    for (index, Rgb(r, g, b)) in pixels.iter().enumerate() {
        if !is_edge(index % cols, index / cols) {
            continue;
        }
        sums[0] += u64::from(*r);
        sums[1] += u64::from(*g);
        sums[2] += u64::from(*b);
        count += 1;
    }
    let [r, g, b] = sums.map(|sum| (sum / count.max(1)) as u8);
    Rgb(r, g, b)
}

fn find_melt_share(distance: usize, reach: usize) -> f32 {
    let share = (distance as f32 / reach as f32).min(1.0);
    share * share * (3.0 - 2.0 * share)
}

pub fn melt_edges(
    pixels: &mut [Rgb],
    edge: Rgb,
    cols: usize,
    pixel_height: usize,
    longest_reach: usize,
) {
    let rows = pixels.len() / cols.max(1);
    let reach = (cols / 8)
        .min(rows * pixel_height / 6)
        .clamp(1, longest_reach);
    for (index, color) in pixels.iter_mut().enumerate() {
        let (col, row) = (index % cols, index / cols);
        let across = col.min(cols - 1 - col);
        let down = row.min(rows - 1 - row) * pixel_height;
        let share = find_melt_share(across, reach) * find_melt_share(down, reach);
        *color = mix(edge, *color, share);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_take_the_edge_color_and_the_middle_stays() {
        let (edge, inside) = (Rgb(10, 20, 30), Rgb(200, 100, 50));
        let mut pixels = vec![inside; 80 * 40];
        melt_edges(&mut pixels, edge, 80, 1, 5);
        for index in [0, 79, 80 * 20, 80 * 20 + 79, 80 * 39, 80 * 39 + 79, 40] {
            assert_eq!(pixels[index], edge, "{index}");
        }
        assert_eq!(pixels[80 * 20 + 40], inside);
        assert_eq!(average_edges(&pixels, 80), edge);
        melt_edges(&mut [], edge, 0, 1, 5);
    }

    #[test]
    fn only_the_border_counts_for_the_edge_color() {
        let mut pixels = vec![Rgb(40, 80, 120); 9];
        pixels[4] = Rgb(255, 255, 255);
        assert_eq!(average_edges(&pixels, 3), Rgb(40, 80, 120));
        assert_eq!(average_edges(&[], 0), Rgb(0, 0, 0));
    }

    struct XorShift(u64);

    impl XorShift {
        fn next_color(&mut self) -> Rgb {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            let bytes = self.0.to_le_bytes();
            Rgb(bytes[0], bytes[1], bytes[2])
        }
    }

    #[test]
    fn maps_to_xterm256_like_python() {
        assert_eq!(xterm256(Rgb(255, 42, 109)), 197);
        assert_eq!(xterm256(Rgb(54, 249, 246)), 87);
        assert_eq!(xterm256(Rgb(26, 21, 40)), 234);
        assert_eq!(xterm256(Rgb(128, 128, 128)), 244);
    }

    #[test]
    fn maps_to_ansi16_by_redmean() {
        assert_eq!(ansi16(Rgb(255, 42, 109)), 9);
        assert_eq!(ansi16(Rgb(54, 249, 246)), 14);
        assert_eq!(ansi16(Rgb(26, 21, 40)), 0);
        assert_eq!(ansi16(Rgb(128, 128, 128)), 8);
    }

    #[test]
    fn mixes_and_ramps() {
        assert_eq!(
            mix(Rgb(0, 0, 0), Rgb(255, 255, 255), 0.5),
            Rgb(127, 127, 127)
        );
        let neon = [Rgb(54, 249, 246), Rgb(185, 103, 255), Rgb(255, 42, 109)];
        assert_eq!(ramp(&neon, 0.5), Rgb(185, 103, 255));
        assert_eq!(ramp(&neon, -1.0), neon[0]);
        assert_eq!(ramp(&neon, 2.0), neon[2]);
    }

    #[test]
    fn xterm256_is_close_to_brute_force() {
        let mut random = XorShift(0x9E37_79B9_7F4A_7C15);
        let mut too_far = 0;
        for _ in 0..20_000 {
            let color = random.next_color();
            let chosen = redmean(color, palette_entry(xterm256(color)));
            let best = (16..=255)
                .map(|index| redmean(color, palette_entry(index)))
                .fold(f32::MAX, f32::min);
            if chosen > best * 1.15 {
                too_far += 1;
            }
        }
        assert!(
            too_far <= 200,
            "{too_far} colors were too far from the best match"
        );
    }

    #[test]
    fn parses_hex() {
        assert_eq!(Rgb::from_hex("#ff2A6d"), Some(Rgb(255, 42, 109)));
        assert_eq!(Rgb::from_hex("ff2a6d"), None);
    }
}
