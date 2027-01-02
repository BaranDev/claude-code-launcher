use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folders::{copy_translated, is_network_path, translate_folder_name, translate_path};
use super::merge::{
    KeyChange, compare_servers, compare_settings, merge_organization, merge_saved_tabs,
    read_local_json,
};
use super::open::{read_manifest, read_small_entry, walk_pack};
use super::{Manifest, PackSource, names};
use crate::organize::{Organization, TabSets};
use crate::profiles::find_shared_dir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Added,
    Changed,
    Same,
}

#[derive(Clone, Debug)]
pub struct UnpackItem {
    pub name: String,
    pub change: Change,
    pub target: PathBuf,
    pub runs_programs: bool,
}

#[derive(Clone, Debug)]
pub struct UnpackPlan {
    pub manifest: Manifest,
    pub items: Vec<UnpackItem>,
    pub runs_programs: Vec<String>,
}

pub(super) struct Unpacker<'a> {
    pub source: &'a PackSource,
    pub manifest: Manifest,
    pub folder_map: &'a [(String, String)],
    local_chats: HashMap<String, PathBuf>,
}

impl<'a> Unpacker<'a> {
    pub(super) fn open(
        pack: &Path,
        source: &'a PackSource,
        folder_map: &'a [(String, String)],
    ) -> Result<Unpacker<'a>, String> {
        let manifest = read_manifest(pack)?;
        walk_pack(pack, &mut |_, _, _| Ok(ControlFlow::Continue(())))?;
        Ok(Unpacker {
            source,
            manifest,
            folder_map,
            local_chats: find_local_chats(&source.claude_dir),
        })
    }

    fn find_project_target(&self, folder: &str, rest: &str) -> PathBuf {
        let projects = self.source.claude_dir.join("projects");
        let (first, tail) = rest.split_once('/').unwrap_or((rest, ""));
        let id = first.strip_suffix(".jsonl").unwrap_or(first);
        let local = self.local_chats.get(id).filter(|_| first != "memory");
        let Some(local) = local else {
            let known = &self.manifest.project_folders;
            let folder = translate_folder_name(folder, known, self.folder_map);
            return join_name(&projects.join(folder), rest);
        };
        match tail.is_empty() {
            true => local.clone(),
            false => join_name(&local.with_extension(""), tail),
        }
    }

    pub(super) fn find_target(&self, name: &str) -> Option<PathBuf> {
        if name == names::MCP {
            return Some(self.source.claude_json.clone());
        }
        if name == names::HISTORY {
            return Some(self.source.claude_dir.join(name));
        }
        if let Some((folder, rest)) = names::split_project_name(name) {
            return Some(self.find_project_target(folder, rest));
        }
        let (root, rest) = name.split_once('/')?;
        match root {
            "claude" => Some(join_name(&self.source.claude_dir, rest)),
            "launcher" if [names::GROUPS, names::SAVED_TABS].contains(&name) => {
                Some(find_shared_dir(&self.source.launcher_dir).join(rest))
            }
            "launcher" => Some(join_name(&self.source.launcher_dir, rest)),
            _ => None,
        }
    }

    pub(super) fn copy_entry(
        &self,
        name: &str,
        body: &mut dyn Read,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        let is_chat_line_file = name.starts_with("claude/projects/") && name.ends_with(".jsonl");
        if !is_chat_line_file {
            return io::copy(body, out).map(|_| ());
        }
        copy_translated(&mut BufReader::new(body), out, "cwd", self.folder_map)
    }
}

fn join_name(base: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(base.to_path_buf(), |path, part| path.join(part))
}

fn find_local_chats(claude_dir: &Path) -> HashMap<String, PathBuf> {
    let mut chats = HashMap::new();
    let Ok(projects) = fs::read_dir(claude_dir.join("projects")) else {
        return chats;
    };
    let files = projects
        .flatten()
        .filter_map(|project| fs::read_dir(project.path()).ok())
        .flat_map(|files| files.flatten());
    for file in files {
        let path = file.path();
        let name = file.file_name();
        let Some(id) = name.to_str().and_then(|name| name.strip_suffix(".jsonl")) else {
            continue;
        };
        chats.insert(id.to_string(), path);
    }
    chats
}

#[derive(Default, PartialEq, Eq)]
pub(super) struct Digest {
    pub length: u64,
    hash: u64,
}

impl Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for byte in bytes {
            self.hash = (self.hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
        self.length += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn digest_file(path: &Path) -> Option<Digest> {
    let mut digest = Digest::default();
    io::copy(&mut fs::File::open(path).ok()?, &mut digest).ok()?;
    Some(digest)
}

fn is_wanted_history(line: &[u8], folder_map: &[(String, String)]) -> bool {
    let Ok(line) = serde_json::from_slice::<Value>(line) else {
        return false;
    };
    let folder = line["project"].as_str().unwrap_or_default();
    !is_network_path(folder) || translate_path(folder, folder_map).is_some()
}

pub(super) fn find_new_history(
    bytes: &[u8],
    target: &Path,
    folder_map: &[(String, String)],
) -> io::Result<Vec<u8>> {
    let wanted: Vec<&[u8]> = bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| is_wanted_history(line, folder_map))
        .collect();
    let wanted = wanted.join(&b'\n');
    let mut translated = Vec::new();
    copy_translated(&mut &wanted[..], &mut translated, "project", folder_map)?;
    let mut missing: Vec<&[u8]> = translated
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .collect();
    let mut present = HashSet::new();
    if let Ok(file) = fs::File::open(target) {
        let wanted: HashSet<&[u8]> = missing.iter().copied().collect();
        for line in BufReader::new(file).split(b'\n') {
            let line = line?;
            present.extend(wanted.get(line.as_slice()).copied());
        }
    }
    missing.retain(|line| !present.contains(line));
    let mut added = missing.join(&b'\n');
    if !added.is_empty() {
        added.push(b'\n');
    }
    Ok(added)
}

pub(super) fn parse_incoming(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes)
        .map_err(|_| "This pack holds a damaged settings file.".to_string())
}

pub(super) fn read_groups(bytes: &[u8]) -> Result<Organization, String> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| toml::from_str(text).ok())
        .ok_or_else(|| "This pack holds a damaged groups file.".to_string())
}

impl Unpacker<'_> {
    pub(super) fn compare_keys(
        &self,
        name: &str,
        bytes: &[u8],
        local: &Value,
    ) -> Result<Vec<KeyChange>, String> {
        let incoming = parse_incoming(bytes)?;
        Ok(match name {
            names::MCP => compare_servers(&incoming, local, self.folder_map),
            _ => compare_settings(&incoming, local),
        })
    }

    fn plan_entry(
        &self,
        name: &str,
        size: u64,
        body: &mut dyn Read,
        items: &mut Vec<UnpackItem>,
    ) -> Result<(), String> {
        let Some(target) = self.find_target(name) else {
            return Ok(());
        };
        let whole = |change| UnpackItem {
            name: name.to_string(),
            change,
            target: target.clone(),
            runs_programs: names::needs_trust(name),
        };
        match name {
            names::SETTINGS | names::MCP => {
                let bytes = read_small_entry(body, size)?;
                let local = read_local_json(&target)?;
                let keys = self.compare_keys(name, &bytes, &local)?;
                items.extend(keys.into_iter().map(|key| UnpackItem {
                    name: key.name,
                    change: key.change,
                    target: target.clone(),
                    runs_programs: key.runs_programs,
                }));
            }
            names::HISTORY => {
                let bytes = read_small_entry(body, size)?;
                let added = find_new_history(&bytes, &target, self.folder_map)
                    .map_err(|error| format!("Could not read your history. {error}"))?;
                items.push(whole(match added.is_empty() {
                    true => Change::Same,
                    false => Change::Added,
                }));
            }
            names::SAVED_TABS => {
                let bytes = read_small_entry(body, size)?;
                let local = TabSets::load(&self.source.launcher_dir);
                let merged = merge_saved_tabs(&local, &bytes, self.folder_map)?;
                items.push(whole(match merged == local {
                    true => Change::Same,
                    false => Change::Added,
                }));
            }
            names::GROUPS if target.exists() => {
                let incoming = read_groups(&read_small_entry(body, size)?)?;
                let local = Organization::load(&self.source.launcher_dir);
                items.push(whole(
                    match merge_organization(&local, &incoming) == local {
                        true => Change::Same,
                        false => Change::Added,
                    },
                ));
            }
            _ => {
                let mut incoming = Digest::default();
                self.copy_entry(name, body, &mut incoming)
                    .map_err(|error| format!("This pack could not be read. {error}"))?;
                items.push(whole(match digest_file(&target) {
                    None => Change::Added,
                    Some(local) if local == incoming => Change::Same,
                    Some(_) => Change::Changed,
                }));
            }
        }
        Ok(())
    }
}

pub(super) fn is_applied_name(name: &str) -> bool {
    name != names::MANIFEST && !name.starts_with("claude/plugins/")
}

pub fn plan_unpack(
    pack: &Path,
    source: &PackSource,
    folder_map: &[(String, String)],
) -> Result<UnpackPlan, String> {
    let unpacker = Unpacker::open(pack, source, folder_map)?;
    let mut items = Vec::new();
    walk_pack(pack, &mut |name, size, body| {
        if is_applied_name(name) {
            unpacker.plan_entry(name, size, body, &mut items)?;
        }
        Ok(ControlFlow::Continue(()))
    })?;
    let runs_programs = items
        .iter()
        .filter(|item| item.runs_programs && item.change != Change::Same)
        .map(|item| item.name.clone())
        .collect();
    Ok(UnpackPlan {
        manifest: unpacker.manifest,
        items,
        runs_programs,
    })
}
