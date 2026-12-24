use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::folder::check_folder_is_allowed;
use super::git::{Git, GitError, join_paths};
use super::snapshot::{Request, find_deadline, record_snapshot};
use super::stage::{is_off_limits, stage_folder};
use super::store::{Store, StoreLock};
use super::{ChangeKind, FileChange, Snapshot};

pub const UNDO_LABEL: &str = "your undo";

struct Session {
    store: Store,
    folder: std::path::PathBuf,
    target: Snapshot,
    deadline: Instant,
    _lock: StoreLock,
}

pub fn preview_restore(
    launcher_dir: &Path,
    folder: &Path,
    id: &str,
) -> Result<Vec<FileChange>, String> {
    let session = open_session(launcher_dir, folder, id)?;
    let git = session
        .store
        .open_git(Some(&session.folder), session.deadline);
    let planned = session
        .store
        .prepare_repository(session.deadline)
        .and_then(|()| stage_folder(&git, &session.folder))
        .and_then(|current| plan_changes(&git, &session, &current.tree));
    planned.map_err(|error| error.describe())
}

pub fn restore(launcher_dir: &Path, folder: &Path, id: &str) -> Result<Snapshot, String> {
    let session = open_session(launcher_dir, folder, id)?;
    let request = Request {
        folder: &session.folder,
        chat_id: "",
        label: UNDO_LABEL,
    };
    let before = record_snapshot(&session.store, &request, session.deadline)
        .map_err(|error| format!("Nothing was changed. {}", error.describe()))?;
    let git = session
        .store
        .open_git(Some(&session.folder), session.deadline);
    let failed = plan_changes(&git, &session, &before.tree)
        .and_then(|changes| apply_changes(&session, &changes))
        .map_err(|error| {
            format!(
                "Undo stopped half way. Pick \"{UNDO_LABEL}\" in the list to go back. {}",
                error.describe()
            )
        })?;
    match failed.first() {
        None => Ok(before),
        Some(first) => Err(format!(
            "{} files could not be put back, for example {first}. Close programs that use them and try again.",
            failed.len()
        )),
    }
}

fn open_session(launcher_dir: &Path, folder: &Path, id: &str) -> Result<Session, String> {
    let folder = check_folder_is_allowed(launcher_dir, folder, std::env::home_dir().as_deref())?;
    let store = Store::find(launcher_dir, &folder);
    let target = store
        .read_snapshots()
        .into_iter()
        .find(|snapshot| snapshot.id == id && !snapshot.is_dropped)
        .ok_or_else(|| "That snapshot does not exist. Pick another one.".to_string())?;
    let deadline = find_deadline(Duration::from_secs(600));
    let lock = store.lock(deadline).map_err(|error| error.describe())?;
    Ok(Session {
        store,
        folder,
        target,
        deadline,
        _lock: lock,
    })
}

fn plan_changes(
    git: &Git,
    session: &Session,
    current_tree: &str,
) -> Result<Vec<FileChange>, GitError> {
    let fields = git.read_paths(&[
        "diff-tree",
        "-r",
        "-z",
        "--name-status",
        "--no-renames",
        current_tree,
        &session.target.tree,
    ])?;
    let skipped = fs::read(session.store.find_skipped_file(&session.target.id))?;
    let skipped: Vec<&[u8]> = skipped
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
        .collect();
    let changes: Vec<FileChange> = fields
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| FileChange {
            path: pair[1].clone(),
            kind: parse_kind(&pair[0]),
        })
        .filter(|change| !is_off_limits(&session.folder, &change.path))
        .filter(|change| !was_skipped_then(change, &skipped))
        .collect();
    let removed: HashSet<String> = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Deleted)
        .map(|change| change.path.to_lowercase())
        .collect();
    Ok(changes
        .into_iter()
        .filter(|change| {
            change.kind != ChangeKind::Added
                || !is_occupied(&session.folder, &change.path, &removed)
        })
        .collect())
}

fn parse_kind(status: &str) -> ChangeKind {
    match status {
        "A" => ChangeKind::Added,
        "D" => ChangeKind::Deleted,
        _ => ChangeKind::Changed,
    }
}

fn was_skipped_then(change: &FileChange, skipped: &[&[u8]]) -> bool {
    if change.kind != ChangeKind::Deleted {
        return false;
    }
    let path = change.path.as_bytes();
    skipped.iter().any(|entry| {
        let is_inside = entry.ends_with(b"/") && path.starts_with(entry);
        is_inside || path == *entry
    })
}

fn is_occupied(folder: &Path, relative: &str, removed: &HashSet<String>) -> bool {
    let is_leaving = |path: &str| removed.contains(&path.to_lowercase());
    let has_file_in_the_way = Path::new(relative)
        .ancestors()
        .skip(1)
        .filter_map(Path::to_str)
        .filter(|parent| !parent.is_empty())
        .any(|parent| folder.join(parent).is_file() && !is_leaving(parent));
    if has_file_in_the_way {
        return true;
    }
    let Ok(found) = fs::symlink_metadata(folder.join(relative)) else {
        return false;
    };
    if !found.is_dir() {
        return !is_leaving(relative);
    }
    let inside = format!("{}/", relative.to_lowercase());
    !removed.iter().any(|path| path.starts_with(&inside))
}

fn apply_changes(session: &Session, changes: &[FileChange]) -> Result<Vec<String>, GitError> {
    let mut failed = Vec::new();
    let (deleted, written): (Vec<&FileChange>, Vec<&FileChange>) = changes
        .iter()
        .partition(|change| change.kind == ChangeKind::Deleted);
    for change in deleted {
        if !delete_file(&session.folder, &change.path) {
            failed.push(change.path.clone());
        }
    }
    let mut ready = Vec::new();
    for change in written {
        match clear_target_dir(&session.folder, &change.path) {
            true => ready.push(change.path.clone()),
            false => failed.push(change.path.clone()),
        }
    }
    write_files(session, &ready)?;
    Ok(failed)
}

fn delete_file(folder: &Path, relative: &str) -> bool {
    let path = folder.join(relative);
    if fs::remove_file(&path).is_err() && fs::symlink_metadata(&path).is_ok() {
        return false;
    }
    for parent in path.ancestors().skip(1) {
        if parent == folder || fs::remove_dir(parent).is_err() {
            break;
        }
    }
    true
}

fn clear_target_dir(folder: &Path, relative: &str) -> bool {
    let path = folder.join(relative);
    let is_dir = fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir());
    !is_dir || fs::remove_dir(path).is_ok()
}

fn write_files(session: &Session, paths: &[String]) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let index_file = session.store.dir.join("restore.index");
    let mut git = session
        .store
        .open_git(Some(&session.folder), session.deadline);
    git.index_file = Some(index_file.clone());
    let written = git
        .run(&["read-tree", &session.target.tree], Vec::new())
        .and_then(|_| {
            git.run(
                &["checkout-index", "--force", "-z", "--stdin"],
                join_paths(paths),
            )
        });
    let _ = fs::remove_file(index_file);
    written.map(|_| ())
}
