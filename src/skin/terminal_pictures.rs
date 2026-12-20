use std::fs;
use std::io::Cursor;

use png::Decoder;

use super::{Skin, SkinIssue, issue, resolve_skin_path};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_DIMENSION: u32 = 2048;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

pub fn find_png_problem(bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_BYTES {
        return Some("is bigger than 8 MiB".to_string());
    }
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Some("is not a PNG file".to_string());
    }
    let reader = match Decoder::new(Cursor::new(bytes)).read_info() {
        Ok(reader) => reader,
        Err(error) => return Some(format!("is not a PNG the launcher can read ({error})")),
    };
    let info = reader.info();
    match info.width > MAX_DIMENSION || info.height > MAX_DIMENSION {
        true => Some(format!(
            "is {}x{}, the limit is {MAX_DIMENSION}x{MAX_DIMENSION}",
            info.width, info.height
        )),
        false => None,
    }
}

fn read_picture_bytes(skin: &Skin, file: &str) -> Result<Vec<u8>, String> {
    if let Some(bytes) = skin.images.get(file) {
        return Ok(bytes.clone());
    }
    let dir = skin.dir.as_ref().ok_or("is not in the skin")?;
    let path = resolve_skin_path(dir, file)?;
    let size = fs::metadata(&path)
        .map_err(|error| format!("could not be read ({error})"))?
        .len();
    if size > MAX_BYTES as u64 {
        return Err("is bigger than 8 MiB".to_string());
    }
    fs::read(path).map_err(|error| format!("could not be read ({error})"))
}

pub fn find_picture_problem(skin: &Skin, file: &str) -> Result<Vec<u8>, String> {
    let bytes = read_picture_bytes(skin, file)?;
    match find_png_problem(&bytes) {
        Some(problem) => Err(problem),
        None => Ok(bytes),
    }
}

pub fn list_terminal_picture_issues(skin: &Skin) -> Vec<SkinIssue> {
    [
        ("terminal.icon", &skin.terminal.icon),
        ("terminal.background", &skin.terminal.background),
    ]
    .into_iter()
    .filter_map(|(key, file)| Some((key, file.as_ref()?)))
    .filter_map(|(key, file)| {
        let problem = find_picture_problem(skin, file).err()?;
        Some(issue(
            key,
            format!("{key} {problem}, the bundled picture is used"),
        ))
    })
    .collect()
}
