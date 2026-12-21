use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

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

pub fn prune_cache(dir: &Path, max_bytes: u64, max_tmp_age: Duration) {
    let _ = try_prune_cache(dir, max_bytes, max_tmp_age);
}

fn is_from_this_version(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(concat!(env!("CARGO_PKG_VERSION"), "-")))
}

fn try_prune_cache(dir: &Path, max_bytes: u64, max_tmp_age: Duration) -> io::Result<()> {
    let now = SystemTime::now();
    let mut entries: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let path = entry.path();
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("tmp") if now.duration_since(modified).unwrap_or_default() > max_tmp_age => {
                let _ = fs::remove_file(&path);
            }
            Some("bin") if !is_from_this_version(&path) => {
                let _ = fs::remove_file(&path);
            }
            Some("bin") => entries.push((modified, metadata.len(), path)),
            _ => {}
        }
    }
    entries.sort_by_key(|(modified, _, _)| *modified);
    let mut total: u64 = entries.iter().map(|(_, length, _)| length).sum();
    for (_, length, path) in entries {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total -= length;
        }
    }
    Ok(())
}

pub fn read_cached(dir: &Path, key: &str) -> Option<Sprite> {
    let path = dir.join(format!("{key}.bin"));
    if fs::metadata(&path).ok()?.len() > 64 * 1024 * 1024 + 12 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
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

    fn write_file_aged(dir: &std::path::Path, name: &str, bytes: usize, age_secs: u64) {
        let path = dir.join(name);
        std::fs::write(&path, vec![0_u8; bytes]).unwrap();
        let modified = std::time::SystemTime::now() - std::time::Duration::from_secs(age_secs);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    fn name_entry(name: &str) -> String {
        format!("{}-{name}.bin", env!("CARGO_PKG_VERSION"))
    }

    #[test]
    fn prune_deletes_pictures_from_other_versions() {
        let dir = tempfile::tempdir().unwrap();
        let longer_version = format!("{}0-a.bin", env!("CARGO_PKG_VERSION"));
        for name in ["0.0.1-a.bin", &longer_version, &name_entry("a")] {
            write_file_aged(dir.path(), name, 10, 100);
        }
        write_file_aged(dir.path(), "chats.json", 10, 100);
        prune_cache(dir.path(), 1000, std::time::Duration::from_secs(3600));
        assert!(!dir.path().join("0.0.1-a.bin").exists());
        assert!(!dir.path().join(longer_version).exists());
        assert!(dir.path().join(name_entry("a")).exists());
        assert!(dir.path().join("chats.json").exists());
    }

    #[test]
    fn prune_deletes_the_least_recently_modified_entries_first() {
        let dir = tempfile::tempdir().unwrap();
        write_file_aged(dir.path(), &name_entry("old"), 10, 300);
        write_file_aged(dir.path(), &name_entry("middle"), 10, 200);
        write_file_aged(dir.path(), &name_entry("new"), 10, 100);
        prune_cache(dir.path(), 25, std::time::Duration::from_secs(3600));
        assert!(!dir.path().join(name_entry("old")).exists());
        assert!(dir.path().join(name_entry("middle")).exists());
        assert!(dir.path().join(name_entry("new")).exists());
        prune_cache(dir.path(), 5, std::time::Duration::from_secs(3600));
        assert!(!dir.path().join(name_entry("middle")).exists());
        assert!(!dir.path().join(name_entry("new")).exists());
    }

    #[test]
    fn prune_leaves_a_cache_under_the_limit_alone() {
        let dir = tempfile::tempdir().unwrap();
        write_file_aged(dir.path(), &name_entry("a"), 10, 300);
        write_file_aged(dir.path(), &name_entry("b"), 10, 100);
        prune_cache(dir.path(), 20, std::time::Duration::from_secs(3600));
        assert!(dir.path().join(name_entry("a")).exists());
        assert!(dir.path().join(name_entry("b")).exists());
    }

    #[test]
    fn prune_deletes_only_temp_files_older_than_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        write_file_aged(dir.path(), "stale.tmp", 10, 7200);
        write_file_aged(dir.path(), "fresh.tmp", 10, 60);
        write_file_aged(dir.path(), "notes.txt", 10, 7200);
        prune_cache(dir.path(), 1000, std::time::Duration::from_secs(3600));
        assert!(!dir.path().join("stale.tmp").exists());
        assert!(dir.path().join("fresh.tmp").exists());
        assert!(dir.path().join("notes.txt").exists());
    }

    #[test]
    fn prune_on_a_missing_folder_is_silent() {
        let dir = tempfile::tempdir().unwrap();
        prune_cache(&dir.path().join("absent"), 10, std::time::Duration::ZERO);
    }
}
