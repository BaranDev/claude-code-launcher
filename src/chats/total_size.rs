use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

#[derive(Clone, Default)]
pub struct TotalSize(Arc<AtomicU64>);

impl TotalSize {
    pub fn read(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn measure(&self, claude_dirs: Vec<PathBuf>) {
        let size = self.0.clone();
        thread::spawn(move || {
            let all = claude_dirs
                .iter()
                .map(|dir| measure_dir(&dir.join("projects")));
            size.store(all.sum(), Ordering::Relaxed);
        });
    }
}

pub fn measure_dir(dir: &Path) -> u64 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn everything_a_chat_keeps_on_the_disk_counts() {
        let claude = tempfile::tempdir().unwrap();
        let agents = claude.path().join("projects/shop/abc/subagents");
        fs::create_dir_all(&agents).unwrap();
        fs::write(claude.path().join("projects/shop/abc.jsonl"), "12345").unwrap();
        fs::write(agents.join("one.jsonl"), "123").unwrap();
        fs::write(claude.path().join("history.jsonl"), "not a chat").unwrap();
        let size = TotalSize::default();
        assert_eq!(size.read(), 0);
        size.measure(vec![claude.path().to_path_buf()]);
        let started = Instant::now();
        while size.read() == 0 && started.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(size.read(), 8);
    }
}
