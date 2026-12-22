use std::collections::HashSet;
use std::fs;
use std::path::Path;

use super::git::{Git, GitError, join_paths};

pub(super) struct StagedState {
    pub(super) tree: String,
    pub(super) skipped: Vec<String>,
}

pub(super) fn is_off_limits(folder: &Path, relative: &str) -> bool {
    Path::new(relative)
        .ancestors()
        .skip(1)
        .filter(|parent| !parent.as_os_str().is_empty())
        .any(|parent| is_foreign_dir(&folder.join(parent)))
}

fn is_foreign_dir(dir: &Path) -> bool {
    let is_link = fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_symlink());
    is_link || fs::symlink_metadata(dir.join(".git")).is_ok()
}

fn is_too_big(folder: &Path, relative: &str) -> bool {
    fs::symlink_metadata(folder.join(relative))
        .is_ok_and(|meta| meta.is_file() && meta.len() > 50 * 1024 * 1024)
}

fn is_left_out(folder: &Path, relative: &str) -> bool {
    relative.ends_with('/') || is_off_limits(folder, relative) || is_too_big(folder, relative)
}

pub(super) fn stage_folder(git: &Git, folder: &Path) -> Result<StagedState, GitError> {
    drop_unwanted_entries(git, folder)?;
    let mut changed = git.read_paths(&["ls-files", "-z", "--modified"])?;
    changed.dedup();
    let untracked = git.read_paths(&["ls-files", "-z", "--others", "--exclude-standard"])?;
    let mut skipped = git.read_paths(&[
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
    ])?;
    for path in untracked {
        git.check_time_left()?;
        match is_left_out(folder, &path) {
            true => skipped.push(path),
            false => changed.push(path),
        }
    }
    for chunk in changed.chunks(500) {
        git.run(
            &[
                "update-index",
                "--add",
                "--remove",
                "--replace",
                "-z",
                "--stdin",
            ],
            join_paths(chunk),
        )?;
    }
    Ok(StagedState {
        tree: git.read_line(&["write-tree"])?,
        skipped,
    })
}

fn drop_unwanted_entries(git: &Git, folder: &Path) -> Result<(), GitError> {
    let ignored: HashSet<String> = git
        .read_paths(&[
            "ls-files",
            "-z",
            "--cached",
            "--ignored",
            "--exclude-standard",
        ])?
        .into_iter()
        .collect();
    let mut unwanted = Vec::new();
    for path in git.read_paths(&["ls-files", "-z", "--cached"])? {
        git.check_time_left()?;
        if ignored.contains(&path) || is_left_out(folder, &path) {
            unwanted.push(path);
        }
    }
    if unwanted.is_empty() {
        return Ok(());
    }
    git.run(
        &["update-index", "--force-remove", "-z", "--stdin"],
        join_paths(&unwanted),
    )?;
    Ok(())
}
