use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::folder::{check_folder_is_allowed, resolve_path};
use super::git::{Git, GitError};
use super::snapshot::find_deadline;
use super::store::Store;
use super::trim::trim_store;
use super::*;

struct Sandbox {
    _root: TempDir,
    launcher: PathBuf,
    project: PathBuf,
}

impl Sandbox {
    fn create() -> Sandbox {
        let root = tempfile::tempdir().unwrap();
        let launcher = root.path().join("launcher");
        let project = root.path().join("my project çğışöü");
        fs::create_dir_all(&launcher).unwrap();
        fs::create_dir_all(&project).unwrap();
        Sandbox {
            _root: root,
            launcher,
            project,
        }
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let path = self.project.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.project.join(name)).unwrap()
    }

    fn has(&self, name: &str) -> bool {
        self.project.join(name).exists()
    }

    fn snap(&self, label: &str) -> Snapshot {
        take_snapshot(
            &self.launcher,
            &self.project,
            "chat-1",
            label,
            Duration::from_secs(120),
        )
        .unwrap()
    }

    fn undo_to(&self, snapshot: &Snapshot) -> Snapshot {
        restore(&self.launcher, &self.project, &snapshot.id).unwrap()
    }

    fn run_git(&self, folder: &Path, args: &[&str]) -> Vec<u8> {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(folder)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        output.stdout
    }
}

#[test]
fn restores_changed_new_deleted_and_binary_files_and_undoes_the_undo() {
    let sandbox = Sandbox::create();
    let binary: Vec<u8> = (0..=255).cycle().take(5000).collect();
    sandbox.write("changed.txt", b"one\r\ntwo\r\n");
    sandbox.write("deleted file ğ.txt", b"keep me");
    sandbox.write("data.bin", &binary);
    sandbox.write(".gitattributes", b"* text=auto eol=lf\n");
    let first = sandbox.snap("first\nsecond line");
    assert_eq!(first.label, "first");
    assert_eq!(first.changed_files, 0);

    sandbox.write("changed.txt", b"other\n");
    sandbox.write("data.bin", b"\0\x01");
    sandbox.write("new dir/yeni ş.txt", b"new");
    fs::remove_file(sandbox.project.join("deleted file ğ.txt")).unwrap();

    let preview = preview_restore(&sandbox.launcher, &sandbox.project, &first.id).unwrap();
    let kind_of = |name: &str| {
        preview
            .iter()
            .find(|change| change.path == name)
            .unwrap()
            .kind
    };
    assert_eq!(preview.len(), 4);
    assert_eq!(kind_of("changed.txt"), ChangeKind::Changed);
    assert_eq!(kind_of("deleted file ğ.txt"), ChangeKind::Added);
    assert_eq!(kind_of("new dir/yeni ş.txt"), ChangeKind::Deleted);
    assert!(sandbox.has("new dir/yeni ş.txt"));

    let before = sandbox.undo_to(&first);
    assert_eq!(before.label, "your undo");
    assert_eq!(before.changed_files, 4);
    assert_eq!(sandbox.read("changed.txt"), b"one\r\ntwo\r\n");
    assert_eq!(sandbox.read("deleted file ğ.txt"), b"keep me");
    assert_eq!(sandbox.read("data.bin"), binary);
    assert!(!sandbox.has("new dir"));

    sandbox.undo_to(&before);
    assert_eq!(sandbox.read("changed.txt"), b"other\n");
    assert_eq!(sandbox.read("new dir/yeni ş.txt"), b"new");
    assert!(!sandbox.has("deleted file ğ.txt"));
    let listed = list_snapshots(&sandbox.launcher, &sandbox.project);
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[2], first);
}

#[test]
fn leaves_ignored_and_big_files_alone() {
    let sandbox = Sandbox::create();
    sandbox.write(".gitignore", b"secret.env\nbuild/\n");
    sandbox.write("secret.env", b"old secret");
    sandbox.write("build/out.o", b"old build");
    let big = fs::File::create(sandbox.project.join("big.iso")).unwrap();
    big.set_len(51 * 1024 * 1024).unwrap();
    drop(big);
    sandbox.write("a.txt", b"1");
    let first = sandbox.snap("first");

    sandbox.write("secret.env", b"new secret");
    sandbox.write("build/out.o", b"new build");
    sandbox.write("a.txt", b"2");
    sandbox.undo_to(&first);
    assert_eq!(sandbox.read("secret.env"), b"new secret");
    assert_eq!(sandbox.read("build/out.o"), b"new build");
    assert!(sandbox.has("big.iso"));
    assert_eq!(sandbox.read("a.txt"), b"1");
}

#[test]
fn keeps_files_that_were_skipped_then_and_are_tracked_now() {
    let sandbox = Sandbox::create();
    sandbox.write(".gitignore", b"secret.env\n");
    sandbox.write("secret.env", b"secret");
    sandbox.write("sub/.git/HEAD", b"ref: refs/heads/main\n");
    fs::create_dir_all(sandbox.project.join("sub/.git/objects")).unwrap();
    fs::create_dir_all(sandbox.project.join("sub/.git/refs")).unwrap();
    sandbox.write("sub/inner.txt", b"inner");
    let first = sandbox.snap("first");

    sandbox.write(".gitignore", b"");
    fs::remove_dir_all(sandbox.project.join("sub/.git")).unwrap();
    sandbox.undo_to(&first);
    assert_eq!(sandbox.read("secret.env"), b"secret");
    assert_eq!(sandbox.read("sub/inner.txt"), b"inner");
    assert_eq!(sandbox.read(".gitignore"), b"secret.env\n");
}

#[test]
fn never_touches_the_users_own_git_or_a_nested_repository() {
    let sandbox = Sandbox::create();
    sandbox.run_git(&sandbox.project, &["init", "--quiet"]);
    sandbox.write("a.txt", b"1");
    sandbox.run_git(&sandbox.project, &["add", "-A"]);
    sandbox.run_git(&sandbox.project, &["commit", "--quiet", "-m", "c"]);
    let nested = sandbox.project.join("nested");
    fs::create_dir_all(&nested).unwrap();
    sandbox.run_git(&nested, &["init", "--quiet"]);
    sandbox.write("nested/b.txt", b"nested");
    let head = sandbox.read(".git/HEAD");
    let status = sandbox.run_git(&sandbox.project, &["status", "--porcelain"]);
    let index = sandbox.read(".git/index");

    let first = sandbox.snap("first");
    sandbox.write("a.txt", b"2");
    sandbox.write("nested/b.txt", b"changed");
    sandbox.undo_to(&first);

    assert_eq!(sandbox.read("a.txt"), b"1");
    assert_eq!(sandbox.read("nested/b.txt"), b"changed");
    assert_eq!(sandbox.read(".git/HEAD"), head);
    assert_eq!(sandbox.read(".git/index"), index);
    assert_eq!(
        sandbox.run_git(&sandbox.project, &["status", "--porcelain"]),
        status
    );
}

#[test]
fn a_time_limit_of_zero_writes_a_dropped_line() {
    let sandbox = Sandbox::create();
    sandbox.write("a.txt", b"1");
    let taken = take_snapshot(
        &sandbox.launcher,
        &sandbox.project,
        "chat-1",
        "hello",
        Duration::ZERO,
    );
    assert!(taken.is_err());
    let listed = list_snapshots(&sandbox.launcher, &sandbox.project);
    assert_eq!(listed.len(), 1);
    assert!(listed[0].is_dropped);
    assert_eq!(listed[0].label, "hello");
    assert!(restore(&sandbox.launcher, &sandbox.project, &listed[0].id).is_err());
    sandbox.snap("after");
}

#[test]
fn trim_keeps_the_newest_snapshot() {
    let sandbox = Sandbox::create();
    sandbox.write("a.txt", b"1");
    sandbox.snap("one");
    sandbox.write("a.txt", b"2");
    sandbox.snap("two");
    sandbox.write("a.txt", b"3");
    let newest = sandbox.snap("three");

    trim_store(&sandbox.launcher, newest.at_ms, 3_600_000, u64::MAX);
    assert_eq!(list_snapshots(&sandbox.launcher, &sandbox.project).len(), 3);
    trim_store(&sandbox.launcher, newest.at_ms, 3_600_000, 0);
    let listed = list_snapshots(&sandbox.launcher, &sandbox.project);
    assert_eq!(listed, vec![newest.clone()]);
    sandbox.write("a.txt", b"4");
    sandbox.undo_to(&newest);
    assert_eq!(sandbox.read("a.txt"), b"3");
}

#[test]
fn refuses_home_drive_root_and_launcher_parents() {
    let sandbox = Sandbox::create();
    let parent = sandbox.launcher.parent().unwrap();
    let root = parent.ancestors().last().unwrap();
    let allow = |folder: &Path, home: Option<&Path>| {
        check_folder_is_allowed(&sandbox.launcher, folder, home)
    };
    assert!(allow(&sandbox.project, Some(&sandbox.project)).is_err());
    assert!(allow(root, None).is_err());
    assert!(allow(parent, None).is_err());
    assert!(allow(&sandbox.launcher, None).is_err());
    assert!(allow(&sandbox.project.join("missing"), None).is_err());
    assert!(allow(&sandbox.project, None).is_ok());
}

#[test]
fn hook_snapshots_only_when_undo_is_on() {
    let sandbox = Sandbox::create();
    sandbox.write("a.txt", b"1");
    let folder = sandbox.project.to_str().unwrap();
    let run = |event: &str, prompt: Option<&str>| {
        run_undo_hook(&sandbox.launcher, event, folder, "chat-1", prompt)
    };
    run("SessionStart", None);
    assert!(list_snapshots(&sandbox.launcher, &sandbox.project).is_empty());

    let mut settings = UndoSettings::load(&sandbox.launcher);
    settings.turn_on(&sandbox.project);
    settings.turn_on(&sandbox.project);
    settings.save(&sandbox.launcher).unwrap();
    assert_eq!(UndoSettings::load(&sandbox.launcher), settings);
    assert_eq!(settings.folders.len(), 1);

    run("SessionStart", None);
    run("Stop", None);
    run("UserPromptSubmit", Some(&"x".repeat(200)));
    let listed = list_snapshots(&sandbox.launcher, &sandbox.project);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].label, "Chat started");
    assert_eq!(listed[0].label.len(), 120);

    settings.turn_off(&sandbox.project);
    assert!(!settings.is_on_for(&sandbox.project));
    assert!(is_git_installed());
}

#[test]
fn over_the_limit_the_whole_process_tree_is_killed() {
    let sandbox = Sandbox::create();
    let git = Git {
        git_dir: sandbox.project.clone(),
        work_tree: None,
        index_file: None,
        deadline: Instant::now() + Duration::from_millis(500),
    };
    sandbox.run_git(&sandbox.project, &["init", "--quiet", "--bare"]);
    let started = Instant::now();
    let ran = git.run(&["-c", "alias.wait=!sleep 30", "wait"], Vec::new());
    assert!(matches!(ran, Err(GitError::TimedOut)));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn copies_of_a_folder_nobody_uses_anymore_go_away() {
    let sandbox = Sandbox::create();
    sandbox.write("a.txt", b"1");
    let only = sandbox.snap("one");
    let store = Store::find(&sandbox.launcher, &resolve_path(&sandbox.project));
    trim_store(&sandbox.launcher, only.at_ms + 1_000, 1_000, u64::MAX);
    assert!(store.dir.is_dir());
    trim_store(&sandbox.launcher, only.at_ms + 1_001, 1_000, u64::MAX);
    assert!(!store.dir.exists());
    sandbox.snap("again");
    assert_eq!(list_snapshots(&sandbox.launcher, &sandbox.project).len(), 1);
}

#[test]
fn over_the_size_limit_only_the_folder_used_last_keeps_a_copy() {
    let sandbox = Sandbox::create();
    let other = sandbox.project.with_file_name("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("b.txt"), "b").unwrap();
    let limit = Duration::from_secs(60);
    take_snapshot(&sandbox.launcher, &other, "chat-2", "old", limit).unwrap();
    std::thread::sleep(Duration::from_millis(5));
    sandbox.write("a.txt", b"1");
    let newest = sandbox.snap("new");
    trim_store(&sandbox.launcher, newest.at_ms, 3_600_000, 0);
    assert!(list_snapshots(&sandbox.launcher, &other).is_empty());
    assert_eq!(list_snapshots(&sandbox.launcher, &sandbox.project).len(), 1);
}

#[test]
fn downloaded_packages_are_never_copied() {
    let sandbox = Sandbox::create();
    sandbox.write("a.txt", b"1");
    sandbox.write("web/node_modules/big/index.js", b"package");
    let before = sandbox.snap("one");
    let store = Store::find(&sandbox.launcher, &resolve_path(&sandbox.project));
    let git = store.open_git(None, find_deadline(Duration::from_secs(60)));
    let files = git
        .read_paths(&["ls-tree", "-r", "-z", "--name-only", &before.tree])
        .unwrap_or_default();
    assert_eq!(files, ["a.txt"]);
    sandbox.write("a.txt", b"2");
    sandbox.undo_to(&before);
    assert_eq!(sandbox.read("a.txt"), b"1");
    assert!(sandbox.has("web/node_modules/big/index.js"));
}
