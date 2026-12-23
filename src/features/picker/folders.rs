use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use super::paths::expand_home;
use crate::chats::Chat;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderRow {
    pub dir: String,
    pub chats: usize,
    pub last_ms: Option<i64>,
}

pub fn find_dir_key(dir: &str) -> String {
    let unified = dir.replace('\\', "/");
    let trimmed = match unified.len() > 1 {
        true => unified.trim_end_matches('/'),
        false => unified.as_str(),
    };
    match cfg!(windows) {
        true => trimmed.to_lowercase(),
        false => trimmed.to_string(),
    }
}

pub fn list_recent_folders(chats: &[Chat]) -> Vec<FolderRow> {
    let mut rows: Vec<FolderRow> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for chat in chats {
        let key = find_dir_key(&chat.dir);
        if let Some(&position) = positions.get(&key) {
            let row = &mut rows[position];
            row.chats += 1;
            row.last_ms = row.last_ms.max(Some(chat.ts_ms));
            continue;
        }
        if !Path::new(&chat.dir).is_dir() {
            continue;
        }
        positions.insert(key, rows.len());
        rows.push(FolderRow {
            dir: chat.dir.clone(),
            chats: 1,
            last_ms: Some(chat.ts_ms),
        });
    }
    rows.sort_by_key(|row| Reverse(row.last_ms));
    rows
}

pub fn looks_like_path(typed: &str) -> bool {
    let typed = trim_typed(typed);
    if typed.contains(['/', '\\']) {
        return true;
    }
    if typed.starts_with(['~', '.']) {
        return true;
    }
    starts_with_drive(typed)
}

pub fn starts_like_path(typed: &str) -> bool {
    let typed = trim_typed(typed);
    let is_drive_path =
        starts_with_drive(typed) && matches!(typed.chars().nth(2), None | Some('/' | '\\'));
    is_drive_path || typed.starts_with('~') || cfg!(unix) && typed.starts_with('/')
}

fn starts_with_drive(typed: &str) -> bool {
    let mut glyphs = typed.chars();
    glyphs
        .next()
        .is_some_and(|glyph| glyph.is_ascii_alphabetic())
        && glyphs.next() == Some(':')
}

pub(crate) fn trim_typed(typed: &str) -> &str {
    typed.trim().trim_matches(['"', '\'']).trim()
}

pub(crate) struct Target {
    pub(crate) parent: PathBuf,
    pub(crate) prefix: String,
    folder: Option<PathBuf>,
}

pub(crate) fn normalize_typed(typed: &str) -> String {
    match typed {
        "~" => "~/".to_string(),
        drive if drive.len() == 2 && starts_with_drive(drive) => format!("{drive}{MAIN_SEPARATOR}"),
        other => other.to_string(),
    }
}

pub(crate) fn locate_typed(typed: &str, home: &Path) -> Option<Target> {
    let typed = normalize_typed(trim_typed(typed));
    if typed.is_empty() {
        return None;
    }
    let absolute = std::path::absolute(expand_home(&typed, home)).ok()?;
    let folder = absolute
        .is_dir()
        .then(|| absolute.components().collect::<PathBuf>());
    if typed.ends_with(['/', '\\']) {
        return Some(Target {
            parent: absolute,
            prefix: String::new(),
            folder,
        });
    }
    let prefix = absolute.file_name()?.to_string_lossy().into_owned();
    Some(Target {
        parent: absolute.parent()?.to_path_buf(),
        prefix,
        folder,
    })
}

pub struct DiskListing {
    parent: PathBuf,
    names: Vec<(String, bool)>,
}

#[cfg(windows)]
fn is_hidden(entry: &fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    let metadata = entry.metadata();
    metadata.is_ok_and(|metadata| metadata.file_attributes() & HIDDEN != 0)
}

#[cfg(not(windows))]
fn is_hidden(_entry: &fs::DirEntry) -> bool {
    false
}

fn is_directory_entry(entry: &fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if kind.is_dir() => true,
        Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
        _ => false,
    }
}

fn is_pack(entry: &fs::DirEntry) -> bool {
    entry.file_name().to_string_lossy().ends_with(".tar.gz")
}

fn read_disk_listing(parent: &Path, takes_packs: bool) -> DiskListing {
    let mut names: Vec<(String, bool)> = fs::read_dir(parent)
        .into_iter()
        .flatten()
        .take(2000)
        .flatten()
        .filter(|entry| is_directory_entry(entry) || takes_packs && is_pack(entry))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_system = is_hidden(&entry) || name.starts_with('$');
            (name, is_system)
        })
        .collect();
    names.sort_by_key(|(name, _)| name.to_lowercase());
    DiskListing {
        parent: parent.to_path_buf(),
        names,
    }
}

fn is_listed_child((name, is_system): &(String, bool), prefix: &str) -> bool {
    let is_unasked = *is_system && prefix.is_empty();
    if is_unasked || name.starts_with('.') && !prefix.starts_with('.') {
        return false;
    }
    name.to_lowercase().starts_with(&prefix.to_lowercase())
}

fn make_row(path: &Path) -> FolderRow {
    FolderRow {
        dir: path.to_string_lossy().into_owned(),
        chats: 0,
        last_ms: None,
    }
}

fn build_disk_rows(target: &Target, listing: &DiskListing) -> Vec<FolderRow> {
    let mut rows: Vec<FolderRow> = target.folder.iter().map(|path| make_row(path)).collect();
    let children = listing
        .names
        .iter()
        .filter(|child| is_listed_child(child, &target.prefix))
        .map(|(name, _)| make_row(&listing.parent.join(name)))
        .filter(|row| {
            target.folder.as_ref().is_none_or(|folder| {
                find_dir_key(&row.dir) != find_dir_key(&folder.to_string_lossy())
            })
        });
    rows.extend(children);
    rows.truncate(200);
    rows
}

pub fn filter_folders(rows: &[FolderRow], typed: &str, matcher: &mut Matcher) -> Vec<usize> {
    if typed.trim().is_empty() {
        return (0..rows.len()).collect();
    }
    let pattern = Pattern::new(
        typed.trim(),
        CaseMatching::Smart,
        Normalization::Smart,
        AtomKind::Fuzzy,
    );
    let mut buffer = Vec::new();
    let mut scored: Vec<(u32, usize)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let haystack = Utf32Str::new(&row.dir, &mut buffer);
        if let Some(score) = pattern.score(haystack, matcher) {
            scored.push((score, index));
        }
    }
    scored.sort_by_key(|&(score, index)| (Reverse(score), Reverse(rows[index].last_ms), index));
    scored.into_iter().map(|(_, index)| index).collect()
}

pub struct FolderList {
    pub rows: Vec<FolderRow>,
    recent: Option<Vec<FolderRow>>,
    disk: Option<DiskListing>,
    takes_packs: bool,
    matcher: Matcher,
}

impl Default for FolderList {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderList {
    pub fn new() -> FolderList {
        FolderList {
            rows: Vec::new(),
            recent: None,
            disk: None,
            takes_packs: false,
            matcher: Matcher::new(Config::DEFAULT),
        }
    }

    pub fn with_packs(mut self, takes_packs: bool) -> FolderList {
        self.takes_packs = takes_packs;
        self
    }

    pub fn refresh(&mut self, chats: &[Chat], typed: &str, home: &Path) {
        let typed = typed.trim();
        if looks_like_path(typed) {
            self.rows = self.list_cached_disk_rows(chats, typed, home);
            return;
        }
        let recent = self
            .recent
            .get_or_insert_with(|| list_recent_folders(chats));
        let order = filter_folders(recent, typed, &mut self.matcher);
        self.rows = order
            .into_iter()
            .map(|index| recent[index].clone())
            .collect();
    }

    fn list_cached_disk_rows(
        &mut self,
        chats: &[Chat],
        typed: &str,
        home: &Path,
    ) -> Vec<FolderRow> {
        let Some(target) = locate_typed(typed, home) else {
            return Vec::new();
        };
        let is_cached = self
            .disk
            .as_ref()
            .is_some_and(|listing| listing.parent == target.parent);
        if !is_cached {
            self.disk = Some(read_disk_listing(&target.parent, self.takes_packs));
        }
        let Some(listing) = &self.disk else {
            return Vec::new();
        };
        let mut rows = build_disk_rows(&target, listing);
        attach_chat_stats(&mut rows, chats);
        rows
    }
}

fn attach_chat_stats(rows: &mut [FolderRow], chats: &[Chat]) {
    let mut stats: HashMap<String, (usize, i64)> = HashMap::new();
    for chat in chats {
        let entry = stats
            .entry(find_dir_key(&chat.dir))
            .or_insert((0, i64::MIN));
        entry.0 += 1;
        entry.1 = entry.1.max(chat.ts_ms);
    }
    for row in rows {
        if let Some(&(count, last_ms)) = stats.get(&find_dir_key(&row.dir)) {
            row.chats = count;
            row.last_ms = Some(last_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list_disk_folders(typed: &str, home: &Path) -> Vec<FolderRow> {
        let Some(target) = locate_typed(typed, home) else {
            return Vec::new();
        };
        let listing = read_disk_listing(&target.parent, false);
        build_disk_rows(&target, &listing)
    }

    fn chat_at(dir: &str, ts_ms: i64) -> Chat {
        Chat {
            id: format!("{dir}-{ts_ms}"),
            dir: dir.to_string(),
            leaf: dir.rsplit(['/', '\\']).next().unwrap_or(dir).to_string(),
            ts_ms,
            title: "t".to_string(),
            branch: None,
            model: None,
            size: 0,
            count: 0,
            prompts: Vec::new(),
            prompts_lower: Vec::new(),
            transcript: std::path::PathBuf::new(),
            ..Chat::default()
        }
    }

    fn make_dirs(root: &Path, names: &[&str]) {
        for name in names {
            fs::create_dir_all(root.join(name)).unwrap();
        }
    }

    fn leaf_names(rows: &[FolderRow]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                Path::new(&row.dir)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    #[test]
    fn only_real_path_starts_turn_a_search_into_folders() {
        for typed in ["~", "~/code", "D:", "D:\\code", "c:/x", " \"D:\\my code\""] {
            assert!(starts_like_path(typed), "{typed}");
        }
        for typed in ["", "q: how", "and/or", "login page", ".env", "\\d"] {
            assert!(!starts_like_path(typed), "{typed}");
        }
    }

    #[test]
    fn system_folders_stay_away_until_they_are_typed() {
        let root = tempfile::tempdir().unwrap();
        for name in ["$Recycle.Bin", "code"] {
            fs::create_dir(root.path().join(name)).unwrap();
        }
        let list = |typed: &str| {
            let typed = format!("{}/{typed}", root.path().display());
            list_disk_folders(&typed, Path::new("/")).len()
        };
        assert_eq!(list(""), 2);
        assert_eq!(list("$re"), 1);
        assert_eq!(list("co"), 1);
    }

    #[test]
    fn recent_folders_are_unique_existing_and_newest_first() {
        let root = tempfile::tempdir().unwrap();
        make_dirs(root.path(), &["old", "new"]);
        let dir = |name: &str| root.path().join(name).to_string_lossy().into_owned();
        let gone = dir("gone");
        let chats = [
            chat_at(&dir("old"), 100),
            chat_at(&gone, 500),
            chat_at(&dir("new"), 300),
            chat_at(&dir("old"), 200),
        ];
        let rows = list_recent_folders(&chats);
        assert_eq!(
            rows,
            vec![
                FolderRow {
                    dir: dir("new"),
                    chats: 1,
                    last_ms: Some(300),
                },
                FolderRow {
                    dir: dir("old"),
                    chats: 2,
                    last_ms: Some(200),
                },
            ]
        );
    }

    #[test]
    fn looks_like_path_cases() {
        for typed in [
            "~",
            "~/code",
            "D:\\x",
            "d:",
            "./a",
            "/usr",
            "foo/bar",
            "\"D:\\x y\"",
        ] {
            assert!(looks_like_path(typed), "{typed}");
        }
        for typed in ["visual effects", "claude", ""] {
            assert!(!looks_like_path(typed), "{typed}");
        }
    }

    #[test]
    fn disk_lists_typed_dir_then_matching_children() {
        let root = tempfile::tempdir().unwrap();
        make_dirs(root.path(), &["alpha", "Alps", "beta"]);
        fs::write(root.path().join("al.txt"), "x").unwrap();
        let base = root.path().to_string_lossy().into_owned();
        let rows = list_disk_folders(&format!("{base}/al"), root.path());
        assert_eq!(leaf_names(&rows), ["alpha", "Alps"]);
        let rows = list_disk_folders(&format!("{base}{MAIN_SEPARATOR}alpha"), root.path());
        assert_eq!(leaf_names(&rows), ["alpha"]);
        let rows = list_disk_folders(&format!("{base}{MAIN_SEPARATOR}"), root.path());
        assert_eq!(
            rows[0].dir,
            std::path::absolute(root.path()).unwrap().to_string_lossy()
        );
        assert_eq!(leaf_names(&rows[1..]), ["alpha", "Alps", "beta"]);
    }

    #[test]
    fn disk_handles_spaces_unicode_quotes_and_home() {
        let root = tempfile::tempdir().unwrap();
        make_dirs(root.path(), &["proj x", "Proje Çalışma", ".hidden"]);
        let base = root.path().to_string_lossy().into_owned();
        let rows = list_disk_folders(&format!("\"{base}/proj x\""), root.path());
        assert_eq!(leaf_names(&rows), ["proj x"]);
        let rows = list_disk_folders(&format!("{base}/proje ç"), root.path());
        assert_eq!(leaf_names(&rows), ["Proje Çalışma"]);
        let rows = list_disk_folders("~/proj x", root.path());
        assert_eq!(leaf_names(&rows), ["proj x"]);
        let rows = list_disk_folders("~", root.path());
        assert_eq!(leaf_names(&rows[1..]), ["proj x", "Proje Çalışma"]);
        let rows = list_disk_folders("~/.h", root.path());
        assert_eq!(leaf_names(&rows), [".hidden"]);
    }

    #[test]
    fn disk_missing_parent_gives_nothing() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().to_string_lossy().into_owned();
        assert!(list_disk_folders(&format!("{base}/nope/deeper"), root.path()).is_empty());
        assert!(list_disk_folders("", root.path()).is_empty());
    }

    #[test]
    fn disk_rows_are_capped() {
        let root = tempfile::tempdir().unwrap();
        for index in 0..230 {
            fs::create_dir_all(root.path().join(format!("d{index:03}"))).unwrap();
        }
        let base = root.path().to_string_lossy().into_owned();
        assert_eq!(
            list_disk_folders(&format!("{base}/d"), root.path()).len(),
            200
        );
    }

    #[test]
    fn filter_ranks_score_then_recency() {
        let row = |dir: &str, last_ms: i64| FolderRow {
            dir: dir.to_string(),
            chats: 1,
            last_ms: Some(last_ms),
        };
        let rows = [
            row("/w/code-old", 100),
            row("/w/zzz", 900),
            row("/w/code-new", 300),
            row("/w/c-o-d-e-x", 500),
        ];
        let mut matcher = Matcher::new(Config::DEFAULT);
        assert_eq!(filter_folders(&rows, "code", &mut matcher), [2, 0, 3]);
        assert_eq!(filter_folders(&rows, "", &mut matcher), [0, 1, 2, 3]);
    }

    #[test]
    fn refresh_reuses_the_listing_inside_one_parent() {
        let root = tempfile::tempdir().unwrap();
        make_dirs(root.path(), &["alpha", "beta"]);
        let base = root.path().to_string_lossy().into_owned();
        let mut list = FolderList::new();
        list.refresh(&[], &format!("{base}/a"), root.path());
        assert_eq!(leaf_names(&list.rows), ["alpha"]);
        make_dirs(root.path(), &["apple"]);
        list.refresh(&[], &format!("{base}/ap"), root.path());
        assert!(list.rows.is_empty());
        list.refresh(&[], &format!("{base}/alpha/"), root.path());
        assert_eq!(leaf_names(&list.rows), ["alpha"]);
    }

    #[test]
    fn disk_rows_get_chat_count_and_last_use_from_loaded_chats() {
        let root = tempfile::tempdir().unwrap();
        make_dirs(root.path(), &["alpha", "beta"]);
        let alpha = root.path().join("alpha").to_string_lossy().into_owned();
        let chats = [chat_at(&alpha, 100), chat_at(&alpha, 400)];
        let base = root.path().to_string_lossy().into_owned();
        let mut list = FolderList::new();
        list.refresh(&chats, &format!("{base}{MAIN_SEPARATOR}"), root.path());
        let by_name = |name: &str| {
            list.rows
                .iter()
                .find(|row| row.dir.ends_with(name))
                .unwrap()
                .clone()
        };
        assert_eq!(
            (by_name("alpha").chats, by_name("alpha").last_ms),
            (2, Some(400))
        );
        assert_eq!((by_name("beta").chats, by_name("beta").last_ms), (0, None));
    }
}
