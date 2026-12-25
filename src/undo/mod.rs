use serde::{Deserialize, Serialize};

mod folder;
mod git;
mod hook;
mod restore;
mod settings;
mod snapshot;
mod stage;
mod store;
mod trim;

#[cfg(test)]
mod tests;

pub use git::is_git_installed;
pub use hook::run_undo_hook;
pub use restore::{UNDO_LABEL, preview_restore, restore};
pub use settings::UndoSettings;
pub use snapshot::{list_snapshots, take_snapshot};
pub use trim::{start_daily_trim, trim_old_copies};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub tree: String,
    pub at_ms: i64,
    pub chat_id: String,
    pub label: String,
    pub is_dropped: bool,
    pub changed_files: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub kind: ChangeKind,
}
