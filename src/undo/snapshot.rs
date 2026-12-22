use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Snapshot;
use super::folder::{check_folder_is_allowed, resolve_path};
use super::git::{GitError, join_paths};
use super::stage::{StagedState, stage_folder};
use super::store::Store;

pub(super) struct Request<'a> {
    pub(super) folder: &'a Path,
    pub(super) chat_id: &'a str,
    pub(super) label: &'a str,
}

pub fn take_snapshot(
    launcher_dir: &Path,
    folder: &Path,
    chat_id: &str,
    label: &str,
    limit: Duration,
) -> Result<Snapshot, String> {
    let folder = check_folder_is_allowed(launcher_dir, folder, std::env::home_dir().as_deref())?;
    let deadline = find_deadline(limit);
    let store = Store::find(launcher_dir, &folder);
    store.create(&folder)?;
    let request = Request {
        folder: &folder,
        chat_id,
        label,
    };
    let taken = store.lock(deadline).and_then(|_lock| {
        record_snapshot(&store, &request, deadline).inspect_err(|_| store.remove_stale_locks())
    });
    taken.map_err(|error| {
        if matches!(error, GitError::TimedOut) {
            let _ = store.append_snapshot(&build_dropped_snapshot(&request));
        }
        error.describe()
    })
}

pub fn list_snapshots(launcher_dir: &Path, folder: &Path) -> Vec<Snapshot> {
    let mut snapshots = Store::find(launcher_dir, &resolve_path(folder)).read_snapshots();
    snapshots.reverse();
    snapshots
}

pub(super) fn find_deadline(limit: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(limit)
        .unwrap_or_else(|| now + Duration::from_secs(86_400))
}

fn read_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

pub(super) fn clip_label(text: &str) -> String {
    let first_line = text.trim().lines().next().unwrap_or_default();
    first_line.trim().chars().take(120).collect()
}

fn build_dropped_snapshot(request: &Request) -> Snapshot {
    let at_ms = read_now_ms();
    Snapshot {
        id: format!("{at_ms}-dropped"),
        tree: String::new(),
        at_ms,
        chat_id: request.chat_id.to_string(),
        label: clip_label(request.label),
        is_dropped: true,
        changed_files: 0,
    }
}

pub(super) fn record_snapshot(
    store: &Store,
    request: &Request,
    deadline: Instant,
) -> Result<Snapshot, GitError> {
    store.prepare_repository(deadline)?;
    let git = store.open_git(Some(request.folder), deadline);
    let StagedState { tree, skipped } = stage_folder(&git, request.folder)?;
    let previous = store
        .read_snapshots()
        .into_iter()
        .rfind(|snapshot| !snapshot.is_dropped);
    let changed_files = match previous {
        Some(previous) => git
            .read_paths(&[
                "diff-tree",
                "-r",
                "-z",
                "--name-only",
                "--no-renames",
                &previous.tree,
                &tree,
            ])?
            .len(),
        None => 0,
    };
    let label = clip_label(request.label);
    let message = match label.is_empty() {
        true => "Snapshot",
        false => label.as_str(),
    };
    let commit = git.read_line(&["commit-tree", "-m", message, &tree])?;
    let at_ms = read_now_ms();
    let id = format!("{at_ms}-{}", commit.chars().take(8).collect::<String>());
    git.run(
        &["update-ref", &format!("refs/snapshots/{id}"), &commit],
        Vec::new(),
    )?;
    let skipped_file = store.find_skipped_file(&id);
    fs::create_dir_all(store.dir.join("skipped"))?;
    fs::write(skipped_file, join_paths(&skipped))?;
    let snapshot = Snapshot {
        id,
        tree,
        at_ms,
        chat_id: request.chat_id.to_string(),
        label,
        is_dropped: false,
        changed_files,
    };
    store.append_snapshot(&snapshot)?;
    Ok(snapshot)
}
