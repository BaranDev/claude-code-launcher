use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;

use super::{Manifest, PackContent, PackFile, PackPlan, PackSource, names, tar};

fn describe_part(name: &str) -> Option<String> {
    if name == names::HISTORY {
        return None;
    }
    if name == names::MCP {
        return Some("MCP servers".to_string());
    }
    if names::find_transcript_id(name).is_some() {
        return Some("chats".to_string());
    }
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        ["claude", "projects", _, "memory", ..] => Some("memory".to_string()),
        ["claude", "projects", ..] => Some("chats".to_string()),
        [_, part, ..] => Some(part.to_string()),
        _ => None,
    }
}

fn build_manifest(source: &PackSource, plan: &PackPlan) -> Manifest {
    let contents: BTreeSet<String> = plan
        .files
        .iter()
        .filter_map(|file| describe_part(&file.name))
        .collect();
    let has_saved_tabs = plan.files.iter().any(|file| file.name == names::SAVED_TABS);
    Manifest {
        format_version: if has_saved_tabs { 2 } else { 1 },
        launcher_version: env!("CARGO_PKG_VERSION").to_string(),
        source_os: std::env::consts::OS.to_string(),
        source_home: source.home.display().to_string(),
        contents: contents.into_iter().collect(),
        blanked_keys: plan.blanked.clone(),
        plugins: plan.plugins.clone(),
        project_folders: plan.project_folders.clone(),
        chat_count: plan.chat_count,
    }
}

fn append_file(out: &mut impl Write, file: &PackFile) -> io::Result<()> {
    match &file.content {
        PackContent::Bytes(bytes) => {
            tar::append_entry(out, &file.name, file.size, &mut bytes.as_slice())
        }
        PackContent::Disk(path) => {
            let mut input: Box<dyn Read> = Box::new(fs::File::open(path)?);
            tar::append_entry(out, &file.name, file.size, &mut input)
        }
    }
}

fn create_private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn write_archive(file: fs::File, manifest: &[u8], plan: &PackPlan) -> io::Result<()> {
    let mut out = GzEncoder::new(BufWriter::new(file), Compression::default());
    let mut body = manifest;
    let size = manifest.len() as u64;
    tar::append_entry(&mut out, names::MANIFEST, size, &mut body)?;
    for file in &plan.files {
        append_file(&mut out, file)?;
    }
    tar::finish_archive(&mut out)?;
    let file = out.finish()?.into_inner()?;
    file.sync_all()
}

fn describe_taken(target: &Path) -> String {
    format!("{} is already there. Pick another name.", target.display())
}

fn move_without_overwrite(temporary: &Path, target: &Path) -> io::Result<()> {
    match fs::hard_link(temporary, target) {
        Ok(()) => fs::remove_file(temporary),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
        Err(_) if target.exists() => Err(io::ErrorKind::AlreadyExists.into()),
        Err(_) => fs::rename(temporary, target),
    }
}

fn find_temporary(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    target.with_file_name(name)
}

pub fn write_pack(source: &PackSource, plan: &PackPlan, target: &Path) -> Result<u64, String> {
    if target.exists() {
        return Err(describe_taken(target));
    }
    let manifest = serde_json::to_vec_pretty(&build_manifest(source, plan))
        .map_err(|error| format!("Could not describe the pack. {error}"))?;
    let temporary = find_temporary(target);
    let describe = |error: io::Error| format!("Could not write {}. {error}", target.display());
    let file = create_private_file(&temporary).map_err(describe)?;
    let written = write_archive(file, &manifest, plan)
        .and_then(|()| move_without_overwrite(&temporary, target));
    written.map_err(|error| {
        let _ = fs::remove_file(&temporary);
        describe(error)
    })?;
    fs::metadata(target)
        .map(|metadata| metadata.len())
        .map_err(describe)
}
