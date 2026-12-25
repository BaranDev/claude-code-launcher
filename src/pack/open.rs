use std::collections::HashSet;
use std::fs;
use std::io::{self, BufReader, Read};
use std::ops::ControlFlow;
use std::path::Path;

use flate2::read::GzDecoder;

use super::{Manifest, names, tar};

const ENTRY_LIMIT: usize = 200_000;
const TOTAL_BYTE_LIMIT: u64 = 50 * 1024 * 1024 * 1024;

pub(super) type Visit<'a> =
    dyn FnMut(&str, u64, &mut dyn Read) -> Result<ControlFlow<()>, String> + 'a;

fn describe_damage(error: io::Error) -> String {
    format!("This pack could not be read. {error}")
}

#[derive(Default)]
struct Limits {
    seen: HashSet<String>,
    total_bytes: u64,
}

impl Limits {
    fn accept(&mut self, name: &str, size: u64) -> Result<(), String> {
        if !names::is_known_place(name) {
            return Err(format!(
                "This pack wants to write {name}, which is not allowed. Do not use this pack."
            ));
        }
        if !self.seen.insert(name.to_lowercase()) {
            return Err(format!(
                "This pack holds {name} twice. Do not use this pack."
            ));
        }
        self.total_bytes = self.total_bytes.saturating_add(size);
        if self.seen.len() > ENTRY_LIMIT || self.total_bytes > TOTAL_BYTE_LIMIT {
            return Err("This pack is too big to unpack.".to_string());
        }
        Ok(())
    }
}

pub(super) fn walk_pack(pack: &Path, visit: &mut Visit) -> Result<(), String> {
    let file = fs::File::open(pack)
        .map_err(|error| format!("Could not open {}. {error}", pack.display()))?;
    let mut input = GzDecoder::new(BufReader::new(file));
    let mut limits = Limits::default();
    let mut pax = tar::PaxValues::default();
    while let Some(header) = tar::read_header(&mut input).map_err(describe_damage)? {
        if header.kind == b'x' {
            pax = tar::read_pax_values(&mut input, header.size).map_err(describe_damage)?;
            continue;
        }
        if header.kind != b'0' && header.kind != 0 {
            return Err("This pack holds a link or a folder entry. Do not use this pack.".into());
        }
        let name = pax.path.take().unwrap_or(header.name);
        let size = pax.size.take().unwrap_or(header.size);
        limits.accept(&name, size)?;
        let mut body = (&mut input).take(size);
        if visit(&name, size, &mut body)?.is_break() {
            return Ok(());
        }
        io::copy(&mut body, &mut io::sink()).map_err(describe_damage)?;
        if body.limit() > 0 {
            return Err("This pack is cut off. Copy it again.".to_string());
        }
        tar::skip_padding(&mut input, size).map_err(describe_damage)?;
    }
    Ok(())
}

pub(super) fn read_small_entry(body: &mut dyn Read, size: u64) -> Result<Vec<u8>, String> {
    if size > 256 * 1024 * 1024 {
        return Err("This pack holds a settings file that is too big.".to_string());
    }
    let mut bytes = Vec::new();
    body.read_to_end(&mut bytes).map_err(describe_damage)?;
    Ok(bytes)
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|_| "This file is not a launcher pack.".to_string())?;
    match manifest.format_version {
        1 | 2 => Ok(manifest),
        0 => Err("This file is not a launcher pack.".to_string()),
        _ => Err("This pack is from a newer launcher. Update the launcher first.".to_string()),
    }
}

pub fn read_manifest(pack: &Path) -> Result<Manifest, String> {
    let mut manifest = None;
    walk_pack(pack, &mut |name, size, body| {
        if name == names::MANIFEST {
            manifest = Some(parse_manifest(&read_small_entry(body, size)?)?);
        }
        Ok(ControlFlow::Break(()))
    })?;
    manifest.ok_or_else(|| "This file is not a launcher pack.".to_string())
}
