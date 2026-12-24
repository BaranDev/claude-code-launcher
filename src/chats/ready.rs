use std::path::Path;

use super::Chat;
use super::index::{IndexProgress, load_indexed_chats};
use super::moved::follow_moved_folders;
use super::retention::{mark_expiring_chats, read_keep_limit};

pub fn load_ready_chats(
    claude_dir: &Path,
    launcher_dir: &Path,
    cache_dir: &Path,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let mut chats = load_indexed_chats(claude_dir, cache_dir, progress);
    follow_moved_folders(&mut chats, launcher_dir);
    let now_ms = jiff::Timestamp::now().as_millisecond();
    mark_expiring_chats(&mut chats, read_keep_limit(claude_dir).days, now_ms);
    chats
}
