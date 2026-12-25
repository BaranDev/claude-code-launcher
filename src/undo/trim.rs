use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::Snapshot;
use super::git::hide_window;
use super::snapshot::find_deadline;
use super::store::{Store, find_undo_dir};
use crate::launch::find_own_exe;

struct Candidate {
    store_index: usize,
    at_ms: i64,
    id: String,
}

fn find_trim_stamp(launcher_dir: &Path) -> PathBuf {
    find_undo_dir(launcher_dir).join("trimmed")
}

pub fn trim_old_copies(launcher_dir: &Path) {
    let _ = fs::write(find_trim_stamp(launcher_dir), "");
    let now_ms = jiff::Timestamp::now().as_millisecond();
    trim_store(launcher_dir, now_ms, 14 * 86_400_000, 2 << 30);
}

fn is_trimmed_today(launcher_dir: &Path) -> bool {
    fs::metadata(find_trim_stamp(launcher_dir))
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age.as_secs() < 86_400))
}

pub fn start_daily_trim(launcher_dir: &Path) {
    if !find_undo_dir(launcher_dir).is_dir() || is_trimmed_today(launcher_dir) {
        return;
    }
    let Ok(exe) = find_own_exe() else {
        return;
    };
    let mut command = Command::new(exe);
    command
        .args(["hook", "trim"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    let _ = command.spawn();
}

fn find_last_use(store: &Store) -> i64 {
    let snapshots = store.read_snapshots();
    snapshots
        .iter()
        .map(|snapshot| snapshot.at_ms)
        .max()
        .unwrap_or(0)
}

fn remove_unused_store(store: &Store, oldest_kept_ms: i64, deadline: Instant) {
    let Ok(_lock) = store.lock(deadline) else {
        return;
    };
    if find_last_use(store) < oldest_kept_ms {
        let _ = fs::remove_dir_all(&store.dir);
    }
}

fn remove_oldest_stores(mut stores: Vec<Store>, max_bytes: u64, deadline: Instant) {
    stores.sort_by_key(find_last_use);
    while stores.len() > 1 && measure_stores(&stores) > max_bytes {
        remove_unused_store(&stores.remove(0), i64::MAX, deadline);
    }
}

pub(super) fn trim_store(launcher_dir: &Path, now_ms: i64, max_age_ms: i64, max_bytes: u64) {
    let deadline = find_deadline(Duration::from_secs(600));
    let oldest_kept_ms = now_ms.saturating_sub(max_age_ms);
    for store in Store::list_all(launcher_dir) {
        remove_unused_store(&store, oldest_kept_ms, deadline);
    }
    let stores = Store::list_all(launcher_dir);
    for store in &stores {
        let expired: Vec<String> = list_droppable(store)
            .into_iter()
            .filter(|snapshot| snapshot.at_ms < oldest_kept_ms)
            .map(|snapshot| snapshot.id)
            .collect();
        drop_snapshots(store, &expired, deadline);
    }
    let mut candidates = list_candidates(&stores);
    while !candidates.is_empty() && measure_stores(&stores) > max_bytes {
        let batch: Vec<Candidate> = candidates.drain(..candidates.len().div_ceil(4)).collect();
        drop_batch(&stores, &batch, deadline);
    }
    remove_oldest_stores(stores, max_bytes, deadline);
}

fn list_droppable(store: &Store) -> Vec<Snapshot> {
    let mut snapshots = store.read_snapshots();
    let newest = snapshots.iter().rposition(|snapshot| !snapshot.is_dropped);
    if let Some(newest) = newest {
        snapshots.remove(newest);
    }
    snapshots
}

fn list_candidates(stores: &[Store]) -> Vec<Candidate> {
    let mut candidates: Vec<Candidate> = stores
        .iter()
        .enumerate()
        .flat_map(|(store_index, store)| {
            list_droppable(store)
                .into_iter()
                .map(move |snapshot| Candidate {
                    store_index,
                    at_ms: snapshot.at_ms,
                    id: snapshot.id,
                })
        })
        .collect();
    candidates.sort_by_key(|candidate| candidate.at_ms);
    candidates
}

fn drop_batch(stores: &[Store], batch: &[Candidate], deadline: Instant) {
    for (index, store) in stores.iter().enumerate() {
        let ids: Vec<String> = batch
            .iter()
            .filter(|candidate| candidate.store_index == index)
            .map(|candidate| candidate.id.clone())
            .collect();
        drop_snapshots(store, &ids, deadline);
    }
}

fn drop_snapshots(store: &Store, ids: &[String], deadline: Instant) {
    if ids.is_empty() {
        return;
    }
    let Ok(_lock) = store.lock(deadline) else {
        return;
    };
    let (dropped, kept): (Vec<Snapshot>, Vec<Snapshot>) = store
        .read_snapshots()
        .into_iter()
        .partition(|snapshot| ids.contains(&snapshot.id));
    if store.replace_snapshots(&kept).is_err() {
        return;
    }
    let git = store.open_git(None, deadline);
    for snapshot in &dropped {
        let _ = fs::remove_file(store.find_skipped_file(&snapshot.id));
    }
    let names = ["for-each-ref", "--format=%(refname)", "refs/snapshots"];
    let refs = git.read_line(&names).unwrap_or_default();
    let is_kept = |name: &str| kept.iter().any(|snapshot| name.ends_with(&snapshot.id));
    for name in refs.lines().filter(|name| !is_kept(name)) {
        let _ = git.run(&["update-ref", "-d", name], Vec::new());
    }
    let _ = git.run(&["gc", "--quiet", "--prune=now"], Vec::new());
}

fn measure_stores(stores: &[Store]) -> u64 {
    stores.iter().map(|store| measure_dir(&store.dir)).sum()
}

fn measure_dir(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => measure_dir(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}
