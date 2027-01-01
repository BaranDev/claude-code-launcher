use std::path::Path;

use super::Chat;
use super::accounts::{load_every_account, mark_expiring_by_account};
use super::index::IndexProgress;
use super::moved::follow_moved_folders;

pub fn load_ready_chats(
    launcher_dir: &Path,
    cache_dir: &Path,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let mut chats = load_every_account(launcher_dir, cache_dir, progress);
    follow_moved_folders(&mut chats, launcher_dir);
    let now_ms = jiff::Timestamp::now().as_millisecond();
    mark_expiring_by_account(&mut chats, launcher_dir, now_ms);
    chats
}
