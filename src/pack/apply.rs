use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::{self, BufWriter, Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::folders::{is_network_path, translate_path};
use super::merge::{merge_organization, merge_saved_tabs, read_local_json, set_key};
use super::open::{read_small_entry, walk_pack};
use super::unpack::{
    Change, UnpackPlan, Unpacker, digest_file, find_new_history, is_applied_name, read_groups,
};
use super::{PackSource, names};
use crate::organize::{Organization, TabSets};

#[derive(Clone, Debug, Default)]
pub struct UnpackReport {
    pub added: Vec<String>,
    pub replaced: Vec<String>,
    pub merged: Vec<String>,
    pub kept: Vec<String>,
    pub left_out_programs: Vec<String>,
    pub missing_folders: Vec<String>,
    pub backup_dir: Option<PathBuf>,
}

fn describe_write(target: &Path, error: io::Error) -> String {
    format!("Could not write {}. {error}", target.display())
}

fn find_temporary(target: &Path) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    target.with_file_name(format!("{name}.{}-{number}.unpack-tmp", std::process::id()))
}

fn create_temporary(temporary: &Path, target: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(temporary)?;
    if let Ok(metadata) = fs::metadata(target) {
        file.set_permissions(metadata.permissions())?;
    }
    Ok(file)
}

fn stage_file(
    target: &Path,
    fill: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<PathBuf> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = find_temporary(target);
    let written = create_temporary(&temporary, target).and_then(|file| {
        let mut out = BufWriter::new(file);
        fill(&mut out)?;
        out.flush()
    });
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })?;
    Ok(temporary)
}

struct Applier<'a> {
    unpacker: Unpacker<'a>,
    take_from_pack: &'a BTreeSet<String>,
    planned: HashMap<&'a str, Change>,
    backup_dir: PathBuf,
    report: UnpackReport,
}

impl Applier<'_> {
    fn back_up(&mut self, target: &Path) -> Result<(), String> {
        if !target.exists() {
            return Ok(());
        }
        let source = self.unpacker.source;
        let roots = [
            ("launcher", &source.launcher_dir),
            ("claude", &source.claude_dir),
            ("home", &source.home),
        ];
        let place = roots
            .iter()
            .find_map(|(label, root)| Some(Path::new(label).join(target.strip_prefix(root).ok()?)))
            .unwrap_or_else(|| Path::new("other").join(target.file_name().unwrap_or_default()));
        let copy = self.backup_dir.join(place);
        if copy.exists() {
            return Ok(());
        }
        let parent = copy.parent().unwrap_or(&self.backup_dir);
        fs::create_dir_all(parent)
            .and_then(|()| fs::copy(target, &copy))
            .map_err(|error| format!("Could not back up {}. {error}", target.display()))?;
        self.report.backup_dir = Some(self.backup_dir.clone());
        Ok(())
    }

    fn swap_in(&mut self, temporary: &Path, target: &Path) -> Result<(), String> {
        let real = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
        let swapped = self.back_up(target).and_then(|()| {
            fs::rename(temporary, &real).map_err(|error| describe_write(target, error))
        });
        swapped.inspect_err(|_| {
            let _ = fs::remove_file(temporary);
        })
    }

    fn write_bytes(&mut self, target: &Path, bytes: &[u8]) -> Result<(), String> {
        let temporary = stage_file(target, |out| out.write_all(bytes))
            .map_err(|error| describe_write(target, error))?;
        self.swap_in(&temporary, target)
    }

    fn apply_keys(&mut self, name: &str, bytes: &[u8], target: &Path) -> Result<(), String> {
        let mut local = read_local_json(target)?;
        let mut has_changes = false;
        for key in self.unpacker.compare_keys(name, bytes, &local)? {
            let is_chosen = self.take_from_pack.contains(&key.name);
            if !self.planned.contains_key(key.name.as_str()) || key.change == Change::Same {
                continue;
            }
            if key.runs_programs && !is_chosen {
                self.report.left_out_programs.push(key.name);
                continue;
            }
            if key.change == Change::Changed && !is_chosen {
                self.report.kept.push(key.name);
                continue;
            }
            if !set_key(&mut local, &key.path, key.value) {
                self.report.kept.push(key.name);
                continue;
            }
            has_changes = true;
            match key.change {
                Change::Added => self.report.added.push(key.name),
                _ => self.report.replaced.push(key.name),
            }
        }
        if !has_changes {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&local).map_err(|error| error.to_string())?;
        self.write_bytes(target, format!("{text}\n").as_bytes())
    }

    fn apply_history(&mut self, bytes: &[u8], target: &Path) -> Result<(), String> {
        let added = find_new_history(bytes, target, self.unpacker.folder_map)
            .map_err(|error| describe_write(target, error))?;
        if added.is_empty() {
            return Ok(());
        }
        let temporary = stage_file(target, |out| {
            let Ok(mut old) = fs::File::open(target) else {
                return out.write_all(&added);
            };
            io::copy(&mut old, out)?;
            if !ends_with_newline(target)? {
                out.write_all(b"\n")?;
            }
            out.write_all(&added)
        })
        .map_err(|error| describe_write(target, error))?;
        self.swap_in(&temporary, target)?;
        self.report.merged.push(names::HISTORY.to_string());
        Ok(())
    }

    fn apply_groups(&mut self, bytes: &[u8], target: &Path) -> Result<(), String> {
        let incoming = read_groups(bytes)?;
        let local = Organization::load(&self.unpacker.source.launcher_dir);
        let merged = merge_organization(&local, &incoming);
        if merged == local {
            return Ok(());
        }
        let text = toml::to_string(&merged).map_err(|error| error.to_string())?;
        self.write_bytes(target, text.as_bytes())?;
        self.report.merged.push(names::GROUPS.to_string());
        Ok(())
    }

    fn apply_saved_tabs(&mut self, bytes: &[u8], target: &Path) -> Result<(), String> {
        let local = TabSets::load(&self.unpacker.source.launcher_dir);
        let merged = merge_saved_tabs(&local, bytes, self.unpacker.folder_map)?;
        if merged == local {
            return Ok(());
        }
        let text = toml::to_string(&merged).map_err(|error| error.to_string())?;
        self.write_bytes(target, text.as_bytes())?;
        self.report.merged.push(names::SAVED_TABS.to_string());
        Ok(())
    }

    fn apply_file(&mut self, name: &str, body: &mut dyn Read, target: &Path) -> Result<(), String> {
        let is_chosen = self.take_from_pack.contains(name);
        if names::needs_trust(name) && !is_chosen && !target.exists() {
            self.report.left_out_programs.push(name.to_string());
            return Ok(());
        }
        let temporary = stage_file(target, |out| self.unpacker.copy_entry(name, body, out))
            .map_err(|error| describe_write(target, error))?;
        let incoming = digest_file(&temporary);
        let local = digest_file(target);
        let is_shorter_chat = names::find_transcript_id(name).is_some()
            && local.as_ref().map(|file| file.length) > incoming.as_ref().map(|file| file.length);
        let is_same = local.is_some() && local == incoming;
        let is_kept = local.is_some() && (!is_chosen || is_shorter_chat);
        if is_same || is_kept {
            let _ = fs::remove_file(&temporary);
            self.report
                .kept
                .extend((!is_same).then(|| name.to_string()));
            return Ok(());
        }
        self.swap_in(&temporary, target)?;
        match local {
            Some(_) => self.report.replaced.push(name.to_string()),
            None => self.report.added.push(name.to_string()),
        }
        Ok(())
    }

    fn apply_entry(&mut self, name: &str, size: u64, body: &mut dyn Read) -> Result<(), String> {
        let Some(target) = self.unpacker.find_target(name) else {
            return Ok(());
        };
        if name == names::SETTINGS || name == names::MCP {
            return self.apply_keys(name, &read_small_entry(body, size)?, &target);
        }
        if !self.planned.contains_key(name) {
            return Ok(());
        }
        match name {
            names::HISTORY => self.apply_history(&read_small_entry(body, size)?, &target),
            names::SAVED_TABS => self.apply_saved_tabs(&read_small_entry(body, size)?, &target),
            names::GROUPS if target.exists() => {
                self.apply_groups(&read_small_entry(body, size)?, &target)
            }
            _ => self.apply_file(name, body, &target),
        }
    }
}

fn ends_with_newline(path: &Path) -> io::Result<bool> {
    use std::io::{Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0u8];
    file.read_exact(&mut last)?;
    Ok(last == *b"\n")
}

fn describe_half_done(problem: String, report: &UnpackReport) -> String {
    let written = report.added.len() + report.replaced.len() + report.merged.len();
    match (&report.backup_dir, written) {
        (_, 0) => problem,
        (None, _) => format!("{problem} {written} items are already here."),
        (Some(backup), _) => format!(
            "{problem} {written} items are already here. The old files are in {}",
            backup.display()
        ),
    }
}

fn find_backup_dir(launcher_dir: &Path, now_ms: i64) -> PathBuf {
    let backups = launcher_dir.join("backup");
    let mut candidate = backups.join(format!("unpack-{now_ms}"));
    let mut suffix = 2;
    while candidate.exists() {
        candidate = backups.join(format!("unpack-{now_ms}-{suffix}"));
        suffix += 1;
    }
    candidate
}

pub fn remove_old_backups(launcher_dir: &Path, now_ms: i64) {
    let Ok(folders) = fs::read_dir(launcher_dir.join("backup")) else {
        return;
    };
    for folder in folders.flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        let made_ms = name
            .strip_prefix("unpack-")
            .and_then(|rest| rest.split('-').next()?.parse::<i64>().ok());
        if made_ms.is_some_and(|made_ms| now_ms - made_ms > 30 * 86_400_000) {
            let _ = fs::remove_dir_all(folder.path());
        }
    }
}

pub fn apply_unpack(
    pack: &Path,
    source: &PackSource,
    plan: &UnpackPlan,
    take_from_pack: &BTreeSet<String>,
    folder_map: &[(String, String)],
    now_ms: i64,
) -> Result<UnpackReport, String> {
    let unpacker = Unpacker::open(pack, source, folder_map)?;
    if unpacker.manifest != plan.manifest {
        return Err("The pack changed since you looked at it. Start again.".to_string());
    }
    let mut applier = Applier {
        unpacker,
        take_from_pack,
        planned: plan
            .items
            .iter()
            .map(|item| (item.name.as_str(), item.change))
            .collect(),
        backup_dir: find_backup_dir(&source.launcher_dir, now_ms),
        report: UnpackReport::default(),
    };
    walk_pack(pack, &mut |name, size, body| {
        if is_applied_name(name) {
            applier.apply_entry(name, size, body)?;
        }
        Ok(ControlFlow::Continue(()))
    })
    .map_err(|problem| describe_half_done(problem, &applier.report))?;
    let mut report = applier.report;
    report.missing_folders = plan
        .manifest
        .project_folders
        .iter()
        .filter_map(|folder| {
            let is_missing = |folder: &str| !Path::new(folder).is_dir();
            match translate_path(folder, folder_map) {
                Some(new) => is_missing(&new).then_some(new),
                None => (is_network_path(folder) || is_missing(folder)).then(|| folder.clone()),
            }
        })
        .collect();
    Ok(report)
}
