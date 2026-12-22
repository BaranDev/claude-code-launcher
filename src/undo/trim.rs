use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::Snapshot;
use super::snapshot::find_deadline;
use super::store::Store;

struct Candidate {
    store_index: usize,
    at_ms: i64,
    id: String,
}

pub fn trim_store(launcher_dir: &Path, now_ms: i64, max_age_ms: i64, max_bytes: u64) {
    let stores = Store::list_all(launcher_dir);
    let deadline = find_deadline(Duration::from_secs(600));
    let oldest_kept_ms = now_ms.saturating_sub(max_age_ms);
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
    for snapshot in dropped.iter().filter(|snapshot| !snapshot.is_dropped) {
        let _ = git.run(
            &[
                "update-ref",
                "-d",
                &format!("refs/snapshots/{}", snapshot.id),
            ],
            Vec::new(),
        );
        let _ = fs::remove_file(store.find_skipped_file(&snapshot.id));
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
