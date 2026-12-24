use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::update::*;

#[test]
fn versions_compare_by_number_not_text() {
    assert!(is_newer("1.0.10", "1.0.9"));
    assert!(is_newer("2.0.0", "1.99.99"));
    assert!(is_newer("1.1.0", "1.0.5"));
    assert!(!is_newer("1.0.1", "1.0.1"));
    assert!(!is_newer("1.0.0", "1.0.1"));
}

#[test]
fn odd_versions_never_count_as_newer() {
    for latest in ["", "1.0", "1.0.1.2", "1.0.x", "v1.0.2", "1.0.2-beta"] {
        assert!(!is_newer(latest, "1.0.1"), "{latest:?}");
    }
    assert!(!is_newer("1.0.2", "dev"));
}

#[test]
fn release_tag_gives_the_version() {
    let json = r#"{"tag_name": "v1.0.2", "name": "v1.0.2"}"#;
    assert_eq!(read_release_version(json), Some("1.0.2".to_string()));
}

#[test]
fn release_without_a_usable_tag_gives_nothing() {
    for json in [
        "",
        "not json",
        r#"{"message": "API rate limit exceeded"}"#,
        r#"{"tag_name": "nightly"}"#,
        r#"{"tag_name": "v1.0.2; rm -rf ~"}"#,
    ] {
        assert_eq!(read_release_version(json), None, "{json:?}");
    }
}

#[test]
fn a_copy_in_the_install_folder_updates_itself() {
    let root = TempDir::new().unwrap();
    let install_dir = root.path().join("Programs").join("claude-launcher");
    fs::create_dir_all(&install_dir).unwrap();
    let exe = install_dir.join("ccl.exe");
    fs::write(&exe, "binary").unwrap();
    assert_eq!(classify_install(&exe, &install_dir), InstallKind::Installer);
}

#[test]
fn other_copies_are_named_by_where_they_live() {
    let install_dir = Path::new("/nowhere/claude-launcher");
    let cases = [
        (
            "/home/u/.npm/_npx/1a2b/node_modules/@barandev/claude-launcher-linux-x64/bin/claude-launcher",
            InstallKind::Npx,
        ),
        (
            "/usr/lib/node_modules/@barandev/claude-launcher-linux-x64/bin/claude-launcher",
            InstallKind::Npm,
        ),
        ("/home/u/.cargo/bin/claude-launcher", InstallKind::Cargo),
        (
            "/home/u/src/claude-code-launcher/target/debug/claude-launcher",
            InstallKind::Other,
        ),
    ];
    for (exe, kind) in cases {
        assert_eq!(classify_install(Path::new(exe), install_dir), kind, "{exe}");
    }
}

#[test]
fn every_aside_copy_of_both_exes_is_found_and_nothing_else() {
    let root = TempDir::new().unwrap();
    let exe = root.path().join("ccl.exe");
    assert!(find_aside_copies_to_clean(&exe).is_empty());
    for name in [
        "ccl.exe.old",
        "ccl.exe.0a1b2c3d.old",
        "ccl.exe.bak",
        "claude-launcher.exe.89abcdef.old",
        "other.exe.old",
    ] {
        fs::write(root.path().join(name), "old").unwrap();
    }
    assert_eq!(
        find_aside_copies_to_clean(&exe),
        [
            root.path().join("ccl.exe.0a1b2c3d.old"),
            root.path().join("ccl.exe.old"),
            root.path().join("claude-launcher.exe.89abcdef.old")
        ]
    );
}

#[test]
fn every_copy_that_cannot_update_itself_says_how() {
    assert!(
        describe_manual_update(InstallKind::Npx).contains("npx @barandev/claude-launcher@latest")
    );
    assert!(
        describe_manual_update(InstallKind::Npm)
            .contains("npm i -g @barandev/claude-launcher@latest")
    );
    assert!(describe_manual_update(InstallKind::Cargo).contains("cargo install --git"));
    assert!(describe_manual_update(InstallKind::Other).contains("#update"));
}

#[test]
fn npm_reply_gives_the_version() {
    assert_eq!(
        read_npm_version(r#"{"version":"1.0.4"}"#),
        Some("1.0.4".to_string())
    );
    assert_eq!(read_npm_version(r#"{"version":"1.0.4 && x"}"#), None);
    assert_eq!(read_npm_version("{}"), None);
}

#[cfg(unix)]
#[test]
fn an_installer_that_could_not_be_downloaded_is_a_failure() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let search_path =
        std::env::join_paths([root.path(), Path::new("/usr/bin"), Path::new("/bin")]).unwrap();
    let run_with = |curl: &str| {
        let file = root.path().join("curl");
        fs::write(&file, format!("#!/bin/sh\n{curl}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        let mut command = build_installer_command(false);
        command.env("PATH", &search_path).output().unwrap()
    };
    assert!(!run_with("exit 22").status.success());
    let good = run_with("echo 'echo it runs \"$HOME\"'");
    assert!(good.status.success());
    assert!(String::from_utf8_lossy(&good.stdout).starts_with("it runs"));
    assert!(!run_with("echo 'exit 3'").status.success());
}
