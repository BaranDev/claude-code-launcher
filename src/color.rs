use serde::{Deserialize, Deserializer};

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

#[cfg(test)]
mod tests {
    use super::*;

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
