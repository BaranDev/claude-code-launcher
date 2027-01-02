use super::install::{BackgroundInstall, InstallPlan, install, pick_error_line};
use crate::setup::update::InstallKind;
use std::time::{Duration, Instant};

fn plan(root: &std::path::Path, kind: InstallKind) -> InstallPlan {
    InstallPlan {
        kind,
        exe: root.join("claude-launcher"),
        latest: "9.9.9".to_string(),
        launcher_dir: root.to_path_buf(),
    }
}

fn wait_for_result(install: &mut BackgroundInstall) -> Result<String, String> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        if let Some(result) = install.poll() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the install did not end");
}

#[test]
fn the_first_error_line_explains_a_failure() {
    let npm = "npm warn old lockfile\nnpm error code EACCES\nnpm error syscall rename\n";
    assert_eq!(pick_error_line(npm), "npm error code EACCES");
    assert_eq!(pick_error_line("one\n\ntwo\n"), "two");
    assert_eq!(pick_error_line(""), "it gave no reason");
}

#[test]
fn an_installer_failure_is_told_in_its_own_words() {
    let powershell = "install failed: checksum mismatch\r\nAt line:1 char:29\r\n    \
        + FullyQualifiedErrorId : install failed: checksum mismatch\r\n";
    assert_eq!(pick_error_line(powershell), "checksum mismatch");
    let wrapped = "install failed: could not replace C:\\ccl.exe \r\n\
        (Access to the path is \r\ndenied.)\r\nAt line:4 char:13\r\n+     catch\r\n";
    assert_eq!(
        pick_error_line(wrapped),
        "could not replace C:\\ccl.exe (Access to the path is denied.)"
    );
    let shell = "curl: (22) The requested URL returned error: 404\n\
        install failed: could not download the binary\n";
    assert_eq!(pick_error_line(shell), "could not download the binary");
}

#[test]
fn a_missing_npm_and_a_second_window_are_explained() {
    let root = tempfile::tempdir().unwrap();
    let plan = plan(root.path(), InstallKind::Npm);
    let no_npm = install(&plan, std::ffi::OsStr::new(""));
    assert_eq!(no_npm, Err("npm was not found on your PATH".to_string()));
    std::fs::write(root.path().join("updating.lock"), "").unwrap();
    let busy = install(&plan, std::ffi::OsStr::new("")).unwrap_err();
    assert!(busy.contains("another launcher window"), "{busy}");
}

#[test]
fn a_failed_install_never_offers_a_restart() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("updating.lock"), "").unwrap();
    let mut updates = BackgroundInstall::default();
    updates.start(plan(root.path(), InstallKind::Npm));
    assert!(wait_for_result(&mut updates).is_err());
    assert_eq!(updates.find_offer(), None);
}

#[test]
fn a_second_yes_waits_for_the_install_that_runs() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut updates = BackgroundInstall::default();
    for root in [&first, &second] {
        std::fs::write(root.path().join("updating.lock"), "").unwrap();
        updates.start(plan(root.path(), InstallKind::Npm));
    }
    assert!(wait_for_result(&mut updates).is_err());
    assert_eq!(std::fs::read_dir(second.path()).unwrap().count(), 1);
}

#[cfg(unix)]
mod with_programs {
    use super::*;
    use crate::updates::install::RestartOffer;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn write_program(path: &Path, text: &str) {
        fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn build_search_path(root: &Path) -> std::ffi::OsString {
        std::env::join_paths([root, Path::new("/usr/bin"), Path::new("/bin")]).unwrap()
    }

    #[test]
    fn npm_installs_the_offered_version_and_the_new_program_must_say_so() {
        let root = tempfile::tempdir().unwrap();
        let exe = root.path().join("claude-launcher");
        write_program(&exe, "echo claude-launcher 1.0.0");
        let npm = root.path().join("npm");
        write_program(
            &npm,
            &format!("echo \"$*\" > {}/asked", root.path().display()),
        );
        let plan = plan(root.path(), InstallKind::Npm);
        let search_path = build_search_path(root.path());
        let elsewhere = install(&plan, &search_path).unwrap_err();
        assert!(elsewhere.contains("another place"), "{elsewhere}");
        assert_eq!(
            fs::read_to_string(root.path().join("asked"))
                .unwrap()
                .trim(),
            "i -g --prefer-online @barandev/claude-launcher@9.9.9"
        );
        write_program(
            &npm,
            &format!(
                "printf '#!/bin/sh\\necho claude-launcher 9.9.9\\n' > {}",
                exe.display()
            ),
        );
        assert_eq!(install(&plan, &search_path), Ok(()));
        assert!(!root.path().join("updating.lock").exists());
        write_program(&npm, "exit 1");
        assert_eq!(install(&plan, &search_path), Ok(()));
    }

    #[test]
    fn a_failed_npm_leaves_its_words_in_the_log() {
        let root = tempfile::tempdir().unwrap();
        write_program(
            &root.path().join("npm"),
            "echo 'npm error code EACCES' >&2; exit 1",
        );
        let failure = install(
            &plan(root.path(), InstallKind::Npm),
            &build_search_path(root.path()),
        );
        assert_eq!(failure, Err("npm error code EACCES".to_string()));
        let log = fs::read_to_string(root.path().join("update.log")).unwrap();
        assert!(log.contains("EACCES"));
    }

    #[test]
    fn a_ready_version_is_offered_until_later() {
        let root = tempfile::tempdir().unwrap();
        write_program(
            &root.path().join("claude-launcher"),
            "echo claude-launcher 9.9.9",
        );
        let mut updates = BackgroundInstall::default();
        updates.start(plan(root.path(), InstallKind::Npm));
        assert_eq!(wait_for_result(&mut updates), Ok("9.9.9".to_string()));
        assert_eq!(updates.find_offer(), Some("9.9.9"));
        updates.offer = RestartOffer::Blocked;
        assert_eq!(updates.find_offer(), None);
        updates.offer_again_when_blocked();
        assert_eq!(updates.find_offer(), Some("9.9.9"));
        updates.offer = RestartOffer::Later;
        updates.offer_again_when_blocked();
        assert_eq!(updates.find_offer(), None);
    }
}
