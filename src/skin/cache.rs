use std::fs;
use std::io;
use std::path::Path;

use crate::skin::image::{Rgba, Sprite};
use crate::term::ColorMode;

pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn cache_key(bytes: &[u8], w: usize, h: usize, mode: ColorMode) -> String {
    let mode_name = match mode {
        ColorMode::TrueColor => "truecolor",
        ColorMode::Palette256 => "256",
        ColorMode::Palette16 => "16",
    };
    format!(
        "{}-{:016x}-{w}x{h}-{mode_name}",
        env!("CARGO_PKG_VERSION"),
        fnv1a(bytes)
    )
}

pub fn read_cached(dir: &Path, key: &str) -> Option<Sprite> {
    let bytes = fs::read(dir.join(format!("{key}.bin"))).ok()?;
    parse_sprite(&bytes)
}

pub fn write_cached(dir: &Path, key: &str, sprite: &Sprite) {
    let _ = try_write_cached(dir, key, sprite);
}

fn try_write_cached(dir: &Path, key: &str, sprite: &Sprite) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let target = dir.join(format!("{key}.bin"));
    let staging = dir.join(format!("{key}.{}.tmp", std::process::id()));
    fs::write(&staging, encode_sprite(sprite))?;
    fs::rename(&staging, target).inspect_err(|_| {
        let _ = fs::remove_file(&staging);
    })
}

fn encode_sprite(sprite: &Sprite) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 + sprite.w * sprite.h * sprite.frames.len() * 4);
    for value in [sprite.w, sprite.h, sprite.frames.len()] {
        bytes.extend((value as u32).to_le_bytes());
    }
    for pixel in sprite.frames.iter().flatten() {
        bytes.extend([pixel.0, pixel.1, pixel.2, pixel.3]);
    }
    bytes
}

fn parse_sprite(bytes: &[u8]) -> Option<Sprite> {
    let header = bytes.get(..12)?;
    let field = |index: usize| {
        let word: [u8; 4] = header[index * 4..index * 4 + 4].try_into().ok()?;
        Some(u32::from_le_bytes(word) as usize)
    };
    let (w, h, frames) = (field(0)?, field(1)?, field(2)?);
    let frame_pixels = w.checked_mul(h)?;
    let expected_length = frame_pixels
        .checked_mul(frames)?
        .checked_mul(4)?
        .checked_add(12)?;
    if frame_pixels == 0 || frames == 0 || bytes.len() != expected_length {
        return None;
    }
    let pixels: Vec<Rgba> = bytes[12..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| Rgba(chunk[0], chunk[1], chunk[2], chunk[3]))
        .collect();
    let frames = pixels
        .chunks_exact(frame_pixels)
        .map(<[Rgba]>::to_vec)
        .collect();
    Some(Sprite { w, h, frames })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::image::{Rgba, Sprite};
    use crate::term::ColorMode;

    fn sample_sprite() -> Sprite {
        Sprite {
            w: 2,
            h: 1,
            frames: vec![
                vec![Rgba(1, 2, 3, 4), Rgba(5, 6, 7, 8)],
                vec![Rgba(9, 10, 11, 12), Rgba(13, 14, 15, 16)],
            ],
        }
    }

    #[test]
    fn cache_key_changes_with_inputs() {
        let base = cache_key(b"png bytes", 34, 16, ColorMode::TrueColor);
        assert_ne!(
            base,
            cache_key(b"other bytes", 34, 16, ColorMode::TrueColor)
        );
        assert_ne!(base, cache_key(b"png bytes", 35, 16, ColorMode::TrueColor));
        assert_ne!(base, cache_key(b"png bytes", 34, 17, ColorMode::TrueColor));
        assert_ne!(base, cache_key(b"png bytes", 34, 16, ColorMode::Palette256));
        assert_ne!(base, cache_key(b"png bytes", 34, 16, ColorMode::Palette16));
        assert_eq!(base, cache_key(b"png bytes", 34, 16, ColorMode::TrueColor));
    }

    #[test]
    fn cache_key_carries_the_crate_version() {
        let key = cache_key(b"x", 1, 1, ColorMode::TrueColor);
        assert!(key.starts_with(env!("CARGO_PKG_VERSION")), "{key}");
    }

    #[test]
    fn fnv1a_matches_the_reference_vectors() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn sprite_round_trips_through_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        write_cached(dir.path(), "key", &sample_sprite());
        assert_eq!(read_cached(dir.path(), "key"), Some(sample_sprite()));
    }

    #[test]
    fn write_creates_a_missing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("b");
        write_cached(&nested, "key", &sample_sprite());
        assert!(nested.join("key.bin").is_file());
    }

    #[test]
    fn truncated_or_missing_files_read_as_a_miss() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_cached(dir.path(), "absent"), None);
        write_cached(dir.path(), "key", &sample_sprite());
        let path = dir.path().join("key.bin");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.pop();
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(read_cached(dir.path(), "key"), None);
        std::fs::write(&path, [1, 2, 3]).unwrap();
        assert_eq!(read_cached(dir.path(), "key"), None);
    }

    #[test]
    fn a_header_that_promises_too_much_is_a_miss() {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = Vec::new();
        for value in [u32::MAX, u32::MAX, u32::MAX] {
            bytes.extend(value.to_le_bytes());
        }
        std::fs::write(dir.path().join("key.bin"), bytes).unwrap();
        assert_eq!(read_cached(dir.path(), "key"), None);
    }

    #[test]
    fn write_failure_is_silent() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, "a file, not a folder").unwrap();
        write_cached(&blocker, "key", &sample_sprite());
        assert_eq!(read_cached(&blocker, "key"), None);
    }
}
