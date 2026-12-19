use std::path::Path;

use tempfile::tempdir;

use super::profile::*;

const GUID: &str = "{5b2f6c1e-8a4d-4f3b-9c7e-2d1a0e6f4b83}";

#[test]
fn launch_expression_quotes_the_exe_and_doubles_apostrophes() {
    assert_eq!(
        build_launch_expression(Some(Path::new(
            "C:\\Users\\O'Brien\\x\\claude-launcher.exe"
        ))),
        "& 'C:\\Users\\O''Brien\\x\\claude-launcher.exe'"
    );
}

#[test]
fn launch_expression_without_exe_is_the_command_name() {
    assert_eq!(build_launch_expression(None), "claude-launcher");
}

#[test]
fn fragment_has_the_profile_fields() {
    let fragment = build_fragment(
        Path::new("C:\\p\\pwsh.exe"),
        "claude-launcher",
        Path::new("C:\\assets"),
    );
    let profile = &fragment["profiles"][0];
    assert_eq!(profile["guid"], GUID);
    assert_eq!(profile["name"], "Claude");
    assert_eq!(
        profile["commandline"],
        "\"C:\\p\\pwsh.exe\" -NoLogo -NoExit -Command \"claude-launcher; if ($LASTEXITCODE -eq 10) { exit 0 }\""
    );
    assert_eq!(profile["startingDirectory"], "%USERPROFILE%");
    assert_eq!(
        profile["icon"],
        Path::new("C:\\assets")
            .join("icon.png")
            .display()
            .to_string()
    );
    assert_eq!(
        profile["backgroundImage"],
        Path::new("C:\\assets").join("bg.png").display().to_string()
    );
    assert_eq!(profile["tabColor"], "#FF2A6D");
    assert_eq!(profile["tabTitle"], "CLAUDE");
    assert_eq!(profile["colorScheme"], "Claude");
    assert_eq!(profile["font"]["face"], "Cascadia Code");
    assert_eq!(profile["font"]["size"], 11);
    assert_eq!(profile["cursorShape"], "filledBox");
    assert_eq!(profile["padding"], "10");
    assert_eq!(profile["opacity"], 90);
    assert_eq!(profile["useAcrylic"], true);
    assert_eq!(profile["backgroundImageOpacity"], 0.18);
    assert_eq!(profile["backgroundImageStretchMode"], "uniformToFill");
    assert_eq!(profile["backgroundImageAlignment"], "bottom");
}

#[test]
fn fragment_has_the_claude_scheme() {
    let fragment = build_fragment(Path::new("pwsh"), "x", Path::new("a"));
    let scheme = &fragment["schemes"][0];
    assert_eq!(scheme["name"], "Claude");
    assert_eq!(scheme["background"], "#1A1528");
    assert_eq!(scheme["foreground"], "#E8E3F5");
    assert_eq!(scheme["cursorColor"], "#FF2A6D");
    assert_eq!(scheme["selectionBackground"], "#495495");
    assert_eq!(scheme["brightWhite"], "#FFFFFF");
    assert_eq!(scheme["purple"], "#B967FF");
    assert_eq!(scheme["brightCyan"], "#9EFFFD");
}

#[test]
fn assets_are_written_byte_for_byte() {
    let dir = tempdir().unwrap();
    let assets = dir.path().join("assets");
    write_assets(&assets).unwrap();
    assert_eq!(
        std::fs::read(assets.join("icon.png")).unwrap(),
        include_bytes!("../../assets/icon.png")
    );
    assert_eq!(
        std::fs::read(assets.join("bg.png")).unwrap(),
        include_bytes!("../../assets/bg.png")
    );
}

#[test]
fn profile_round_trip() {
    let local = tempdir().unwrap();
    let assets = local.path().join("assets");
    assert!(!is_profile_on(local.path()));
    write_profile(local.path(), &assets, Path::new("pwsh"), "claude-launcher").unwrap();
    assert!(is_profile_on(local.path()));
    let text = std::fs::read_to_string(find_fragment_path(local.path())).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["profiles"][0]["guid"], GUID);
    assert!(assets.join("icon.png").is_file());
    remove_profile(local.path()).unwrap();
    assert!(!is_profile_on(local.path()));
    remove_profile(local.path()).unwrap();
}

#[test]
fn fragment_path_is_under_windows_terminal_fragments() {
    let path = find_fragment_path(Path::new("L"));
    assert!(
        path.ends_with(
            Path::new("Microsoft")
                .join("Windows Terminal")
                .join("Fragments")
                .join("claude-code-launcher")
                .join("claude-code-launcher.json")
        )
    );
}
