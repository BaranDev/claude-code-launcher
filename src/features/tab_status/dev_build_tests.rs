use std::fs;
use std::path::{Path, PathBuf};

use super::dev_build::find_exe_to_keep;
use super::{build_hook_command, build_hooks_json, write_hooks_file};

struct Rig {
    root: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        let rig = Rig {
            root: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(rig.claude_dir()).unwrap();
        rig.make_exe("target/release");
        fs::write(rig.root.path().join("target/.rustc_info.json"), "{}").unwrap();
        rig
    }

    fn claude_dir(&self) -> PathBuf {
        self.root.path().join("claude")
    }

    fn launcher_dir(&self) -> PathBuf {
        self.claude_dir().join("launcher")
    }

    fn make_exe(&self, folder: &str) -> PathBuf {
        let folder = folder
            .split('/')
            .fold(self.root.path().to_path_buf(), |path, part| path.join(part));
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join(match cfg!(windows) {
            true => "claude-launcher.exe",
            false => "claude-launcher",
        });
        fs::write(&exe, "binary").unwrap();
        exe
    }

    fn find_kept(&self, current_exe: &Path) -> Option<PathBuf> {
        find_exe_to_keep(current_exe, &self.launcher_dir(), &self.claude_dir())
    }
}

#[test]
fn a_cargo_build_keeps_the_program_the_launcher_hooks_use() {
    let rig = Rig::new();
    let installed = rig.make_exe("npm/bin");
    write_hooks_file(&rig.launcher_dir(), &installed).unwrap();
    for folder in ["target/release", "target/x86_64-pc-windows-msvc/debug"] {
        assert_eq!(
            rig.find_kept(&rig.make_exe(folder)),
            Some(installed.clone())
        );
    }
}

#[test]
fn a_cargo_build_keeps_the_program_the_global_hooks_use() {
    let rig = Rig::new();
    let installed = rig.make_exe("npm/bin");
    let hooks = build_hooks_json(&build_hook_command(&installed).unwrap());
    fs::write(rig.claude_dir().join("settings.json"), hooks.to_string()).unwrap();
    assert_eq!(
        rig.find_kept(&rig.make_exe("target/release")),
        Some(installed)
    );
}

#[test]
fn an_installed_program_takes_the_hooks_over() {
    let rig = Rig::new();
    write_hooks_file(&rig.launcher_dir(), &rig.make_exe("npm/bin")).unwrap();
    assert_eq!(rig.find_kept(&rig.make_exe("newer/bin")), None);
}

#[test]
fn a_cargo_build_replaces_missing_and_dev_programs() {
    let rig = Rig::new();
    let current = rig.make_exe("target/release");
    assert_eq!(rig.find_kept(&current), None);
    let removed = rig.make_exe("npm/bin");
    write_hooks_file(&rig.launcher_dir(), &removed).unwrap();
    fs::remove_file(&removed).unwrap();
    assert_eq!(rig.find_kept(&current), None);
    write_hooks_file(&rig.launcher_dir(), &rig.make_exe("target/debug")).unwrap();
    assert_eq!(rig.find_kept(&current), None);
}
