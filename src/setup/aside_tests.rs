use std::fs;

use tempfile::tempdir;

use super::aside::*;

#[test]
fn plain_and_hex_old_names_are_aside_copies() {
    assert!(is_aside_name("ccl.exe", "ccl.exe.old"));
    assert!(is_aside_name("ccl.exe", "ccl.exe.0a1b2c3d.old"));
}

#[test]
fn other_names_are_not_aside_copies() {
    for name in [
        "ccl.exe",
        "ccl.exe.bak",
        "ccl.exe.0A1B2C3D.old",
        "ccl.exe.1234567.old",
        "ccl.exe.123456789.old",
        "ccl.exe.zzzzzzzz.old",
        "ccl.exe..old",
        "ccl.exe.x.old",
        "claude-launcher.exe.old",
        "xccl.exe.old",
    ] {
        assert!(!is_aside_name("ccl.exe", name), "{name}");
    }
}

#[test]
fn a_free_old_name_is_reused() {
    let folder = tempdir().unwrap();
    let target = folder.path().join("ccl.exe");
    fs::write(&target, b"current").unwrap();
    fs::write(folder.path().join("ccl.exe.old"), b"stale").unwrap();
    let aside = move_aside(&target).unwrap();
    assert_eq!(aside, folder.path().join("ccl.exe.old"));
    assert_eq!(fs::read(aside).unwrap(), b"current");
    assert!(!target.exists());
}

#[cfg(windows)]
#[test]
fn a_busy_old_name_moves_the_file_to_a_unique_name() {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    let folder = tempdir().unwrap();
    let target = folder.path().join("ccl.exe");
    let old = folder.path().join("ccl.exe.old");
    fs::write(&target, b"current").unwrap();
    fs::write(&old, b"running").unwrap();
    let busy = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&old)
        .unwrap();
    let aside = move_aside(&target).unwrap();
    let name = aside.file_name().unwrap().to_string_lossy().into_owned();
    assert_ne!(aside, old);
    assert!(is_aside_name("ccl.exe", &name), "{name}");
    assert_eq!(fs::read(&aside).unwrap(), b"current");
    assert!(!target.exists());
    drop(busy);
    assert_eq!(fs::read(&old).unwrap(), b"running");
}

#[test]
fn removing_aside_copies_keeps_everything_else() {
    let folder = tempdir().unwrap();
    let exe = folder.path().join("ccl.exe");
    for name in [
        "ccl.exe",
        "ccl.exe.old",
        "ccl.exe.0a1b2c3d.old",
        "ccl.exe.bak",
    ] {
        fs::write(folder.path().join(name), b"x").unwrap();
    }
    remove_aside_copies(&exe);
    let mut left: Vec<String> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["ccl.exe", "ccl.exe.bak"]);
}
