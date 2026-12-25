use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::Snapshot;
use super::folder::build_folder_key;
use super::git::{Git, GitError};
use crate::skin::cache::fnv1a;

pub(super) struct Store {
    pub(super) dir: PathBuf,
}

pub(super) struct StoreLock {
    _file: File,
}

pub(super) fn find_undo_dir(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join("undo")
}

impl Store {
    pub(super) fn find(launcher_dir: &Path, folder: &Path) -> Store {
        let hash = fnv1a(build_folder_key(folder).as_bytes());
        Store {
            dir: find_undo_dir(launcher_dir).join(format!("{hash:016x}")),
        }
    }

    pub(super) fn list_all(launcher_dir: &Path) -> Vec<Store> {
        let Ok(entries) = fs::read_dir(find_undo_dir(launcher_dir)) else {
            return Vec::new();
        };
        entries
            .flatten()
            .map(|entry| Store { dir: entry.path() })
            .filter(|store| store.dir.join("folder.txt").is_file())
            .collect()
    }

    pub(super) fn create(&self, folder: &Path) -> Result<(), String> {
        fs::create_dir_all(&self.dir)
            .and_then(|()| {
                fs::write(
                    self.dir.join("folder.txt"),
                    folder.to_string_lossy().as_bytes(),
                )
            })
            .map_err(|error| format!("Could not create the undo store. {error}"))
    }

    pub(super) fn lock(&self, deadline: Instant) -> Result<StoreLock, GitError> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("busy.lock"))?;
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::Error(error)) => return Err(error.into()),
                Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                    return Err(GitError::TimedOut);
                }
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
            }
        }
        self.remove_stale_locks();
        Ok(StoreLock { _file: file })
    }

    pub(super) fn remove_stale_locks(&self) {
        let _ = fs::remove_file(self.dir.join("index.lock"));
        let _ = fs::remove_file(self.dir.join("restore.index.lock"));
    }

    pub(super) fn open_git(&self, work_tree: Option<&Path>, deadline: Instant) -> Git {
        Git {
            git_dir: self.dir.clone(),
            work_tree: work_tree.map(Path::to_path_buf),
            index_file: None,
            deadline,
        }
    }

    pub(super) fn prepare_repository(&self, deadline: Instant) -> Result<(), GitError> {
        let ready = self.dir.join("ready-2");
        if ready.is_file() {
            return Ok(());
        }
        let git = self.open_git(None, deadline);
        git.run(&["init", "--quiet", "--bare"], Vec::new())?;
        fs::create_dir_all(self.dir.join("info"))?;
        fs::write(
            self.dir.join("info").join("attributes"),
            "* -text !eol -filter -ident -working-tree-encoding\n",
        )?;
        fs::write(
            self.dir.join("info").join("exclude"),
            "node_modules/\n.venv/\n__pycache__/\n.gradle/\n.next/\n.dart_tool/\n",
        )?;
        fs::write(ready, "")?;
        Ok(())
    }

    pub(super) fn read_snapshots(&self) -> Vec<Snapshot> {
        let Ok(file) = File::open(self.dir.join("snapshots.jsonl")) else {
            return Vec::new();
        };
        BufReader::new(file)
            .split(b'\n')
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_slice(&line).ok())
            .collect()
    }

    pub(super) fn append_snapshot(&self, snapshot: &Snapshot) -> io::Result<()> {
        let mut line = serde_json::to_string(snapshot).map_err(io::Error::other)?;
        line.push('\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("snapshots.jsonl"))?
            .write_all(line.as_bytes())
    }

    pub(super) fn replace_snapshots(&self, snapshots: &[Snapshot]) -> io::Result<()> {
        let mut text = String::new();
        for snapshot in snapshots {
            text.push_str(&serde_json::to_string(snapshot).map_err(io::Error::other)?);
            text.push('\n');
        }
        let temporary = self.dir.join("snapshots.jsonl.tmp");
        fs::write(&temporary, text)?;
        fs::rename(temporary, self.dir.join("snapshots.jsonl"))
    }

    pub(super) fn find_skipped_file(&self, id: &str) -> PathBuf {
        self.dir.join("skipped").join(id)
    }
}
