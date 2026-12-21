use std::fs;
use std::path::Path;

use tempfile::tempdir;

use super::claude_tab::{is_exe_inside, read_terminal_settings, should_reopen_in_claude_tab};
use super::profile::{CLAUDE_PROFILE_GUID, build_launch_expression};

const POWERSHELL_PROFILE: &str = "{61c54bbd-c2c6-5271-96e7-009a87ff44bf}";

fn installed_exe() -> &'static Path {
    Path::new("C:\\Users\\me\\AppData\\Local\\Programs\\claude-launcher\\claude-launcher.exe")
}

fn build_fragment_text(exe: &Path) -> String {
    let commandline = format!(
        "\"pwsh.exe\" -NoLogo -NoExit -Command \"{}; if ($LASTEXITCODE -eq 10) {{ exit 0 }}\"",
        build_launch_expression(exe)
    );
    serde_json::json!({ "profiles": [{ "guid": CLAUDE_PROFILE_GUID, "commandline": commandline }] })
        .to_string()
}

fn build_terminal_settings_text() -> String {
    format!("{{ \"profiles\": {{ \"list\": [{{ \"guid\": \"{CLAUDE_PROFILE_GUID}\" }}] }} }}")
}

fn decide(pairs: &[(&str, &str)], fragment_text: &str, terminal_settings_text: &str) -> bool {
    let read_env = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
            .unwrap_or_default()
    };
    should_reopen_in_claude_tab(
        &read_env,
        fragment_text,
        terminal_settings_text,
        installed_exe(),
    )
}

fn decide_in_tab(pairs: &[(&str, &str)]) -> bool {
    decide(
        pairs,
        &build_fragment_text(installed_exe()),
        &build_terminal_settings_text(),
    )
}

#[test]
fn reopens_from_another_terminal_profile() {
    assert!(decide_in_tab(&[
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", POWERSHELL_PROFILE)
    ]));
}

#[test]
fn stays_outside_windows_terminal() {
    assert!(!decide_in_tab(&[("WT_PROFILE_ID", POWERSHELL_PROFILE)]));
}

#[test]
fn stays_when_the_terminal_does_not_name_its_profile() {
    assert!(!decide_in_tab(&[("WT_SESSION", "session")]));
}

#[test]
fn stays_in_the_claude_profile_whatever_the_letter_case() {
    let lowercase = CLAUDE_PROFILE_GUID.to_lowercase();
    assert!(!decide_in_tab(&[
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", CLAUDE_PROFILE_GUID)
    ]));
    assert!(!decide_in_tab(&[
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", &lowercase)
    ]));
}

#[test]
fn stays_in_an_editor_terminal_started_from_a_windows_terminal_tab() {
    for marker in ["TERM_PROGRAM", "TERMINAL_EMULATOR"] {
        assert!(!decide_in_tab(&[
            ("WT_SESSION", "session"),
            ("WT_PROFILE_ID", POWERSHELL_PROFILE),
            (marker, "vscode")
        ]));
    }
}

#[test]
fn stays_until_windows_terminal_has_loaded_the_profile() {
    let pairs = [
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", POWERSHELL_PROFILE),
    ];
    assert!(!decide(
        &pairs,
        &build_fragment_text(installed_exe()),
        "{ \"profiles\": { \"list\": [] } }"
    ));
}

#[test]
fn stays_when_the_profile_launches_another_copy() {
    let pairs = [
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", POWERSHELL_PROFILE),
    ];
    let fragment = build_fragment_text(Path::new("C:\\elsewhere\\claude-launcher.exe"));
    assert!(!decide(&pairs, &fragment, &build_terminal_settings_text()));
}

#[test]
fn stays_when_the_profile_is_missing_or_broken() {
    let pairs = [
        ("WT_SESSION", "session"),
        ("WT_PROFILE_ID", POWERSHELL_PROFILE),
    ];
    for fragment in [
        "",
        "{ not json",
        "{ \"profiles\": [] }",
        "{ \"profiles\": [{}] }",
    ] {
        assert!(!decide(&pairs, fragment, &build_terminal_settings_text()));
    }
}

#[test]
fn exe_inside_checks_the_real_folder() {
    let root = tempdir().unwrap();
    let install_dir = root.path().join("claude-launcher");
    let elsewhere = root.path().join("target");
    fs::create_dir_all(&install_dir).unwrap();
    fs::create_dir_all(&elsewhere).unwrap();
    assert!(is_exe_inside(&install_dir.join("ccl.exe"), &install_dir));
    assert!(is_exe_inside(
        &install_dir.join(".").join("claude-launcher.exe"),
        &install_dir
    ));
    assert!(!is_exe_inside(
        &elsewhere.join("claude-launcher.exe"),
        &install_dir
    ));
    assert!(!is_exe_inside(
        &root.path().join("missing").join("ccl.exe"),
        &install_dir
    ));
}

#[test]
fn terminal_settings_come_from_packaged_and_unpackaged_terminals() {
    let local = tempdir().unwrap();
    let stable = local
        .path()
        .join("Packages")
        .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
        .join("LocalState");
    let unpackaged = local.path().join("Microsoft").join("Windows Terminal");
    let unrelated = local
        .path()
        .join("Packages")
        .join("Other.App")
        .join("LocalState");
    for folder in [&stable, &unpackaged, &unrelated] {
        fs::create_dir_all(folder).unwrap();
    }
    fs::write(stable.join("settings.json"), "stable").unwrap();
    fs::write(unpackaged.join("settings.json"), "unpackaged").unwrap();
    fs::write(unrelated.join("settings.json"), "unrelated").unwrap();
    let text = read_terminal_settings(local.path());
    assert!(text.contains("stable"));
    assert!(text.contains("unpackaged"));
    assert!(!text.contains("unrelated"));
}
