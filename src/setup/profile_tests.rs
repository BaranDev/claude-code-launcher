use std::path::Path;

use tempfile::tempdir;

use super::profile::*;
use crate::color::Rgb;
use crate::skin::{Colors, TerminalLook, TerminalScheme, builtin_skin};

const GUID: &str = "{5b2f6c1e-8a4d-4f3b-9c7e-2d1a0e6f4b83}";

#[test]
fn launch_expression_quotes_the_exe_and_doubles_apostrophes() {
    assert_eq!(
        build_launch_expression(Path::new("C:\\Users\\O'Brien\\x\\claude-launcher.exe")),
        "& 'C:\\Users\\O''Brien\\x\\claude-launcher.exe'"
    );
}

#[test]
fn fragment_has_the_profile_fields() {
    let fragment = build_fragment(
        Path::new("C:\\p\\pwsh.exe"),
        "claude-launcher",
        Path::new("C:\\assets"),
        &TerminalLook::default(),
        &Colors::default(),
    );
    let profile = &fragment["profiles"][0];
    assert_eq!(profile["guid"], GUID);
    assert_eq!(profile["name"], "Claude Launcher");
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
    assert_eq!(profile["tabTitle"], "Claude Launcher");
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
    let fragment = build_fragment(
        Path::new("pwsh"),
        "x",
        Path::new("a"),
        &TerminalLook::default(),
        &Colors::default(),
    );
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
    write_assets_for(&assets, &builtin_skin()).unwrap();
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
    write_profile(
        local.path(),
        &assets,
        Path::new("pwsh"),
        "claude-launcher",
        &builtin_skin(),
    )
    .unwrap();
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

#[test]
fn default_look_reproduces_todays_fragment() {
    let assets = Path::new("a");
    let fragment = build_fragment(
        Path::new("pwsh"),
        "x",
        assets,
        &TerminalLook::default(),
        &builtin_skin().colors,
    );
    let expected = serde_json::json!({
        "profiles": [{
            "guid": GUID,
            "name": "Claude Launcher",
            "commandline": "\"pwsh\" -NoLogo -NoExit -Command \"x; if ($LASTEXITCODE -eq 10) { exit 0 }\"",
            "startingDirectory": "%USERPROFILE%",
            "icon": assets.join("icon.png").display().to_string(),
            "tabColor": "#FF2A6D",
            "tabTitle": "Claude Launcher",
            "colorScheme": "Claude",
            "font": { "face": "Cascadia Code", "size": 11 },
            "cursorShape": "filledBox",
            "padding": "10",
            "opacity": 90,
            "useAcrylic": true,
            "backgroundImage": assets.join("bg.png").display().to_string(),
            "backgroundImageOpacity": 0.18,
            "backgroundImageStretchMode": "uniformToFill",
            "backgroundImageAlignment": "bottom"
        }],
        "schemes": [{
            "name": "Claude",
            "background": "#1A1528",
            "foreground": "#E8E3F5",
            "cursorColor": "#FF2A6D",
            "selectionBackground": "#495495",
            "black": "#262335",
            "red": "#FE4450",
            "green": "#72F1B8",
            "yellow": "#FEDE5D",
            "blue": "#2EE2FA",
            "purple": "#B967FF",
            "cyan": "#36F9F6",
            "white": "#E8E3F5",
            "brightBlack": "#848BBD",
            "brightRed": "#FF2A6D",
            "brightGreen": "#A6FFD6",
            "brightYellow": "#FFF59D",
            "brightBlue": "#8D98FC",
            "brightPurple": "#D06FF3",
            "brightCyan": "#9EFFFD",
            "brightWhite": "#FFFFFF"
        }]
    });
    assert_eq!(fragment, expected);
}

#[test]
fn custom_look_sets_picture_opacity_font_and_scheme() {
    let look = TerminalLook {
        background_opacity: 0.5,
        opacity: 70,
        acrylic: false,
        font: "Fira Code".to_string(),
        font_size: 14,
        scheme: Some(TerminalScheme {
            background: Rgb(1, 2, 3),
            foreground: Rgb(4, 5, 6),
            cursor: Rgb(7, 8, 9),
            selection: Rgb(10, 11, 12),
            black: Rgb(0, 0, 0),
            red: Rgb(255, 0, 0),
            green: Rgb(0, 255, 0),
            yellow: Rgb(255, 255, 0),
            blue: Rgb(0, 0, 255),
            purple: Rgb(255, 0, 255),
            cyan: Rgb(0, 255, 255),
            white: Rgb(250, 250, 250),
            bright_black: Rgb(16, 16, 16),
            bright_red: Rgb(255, 16, 16),
            bright_green: Rgb(16, 255, 16),
            bright_yellow: Rgb(255, 255, 16),
            bright_blue: Rgb(16, 16, 255),
            bright_purple: Rgb(255, 16, 255),
            bright_cyan: Rgb(16, 255, 255),
            bright_white: Rgb(255, 255, 255),
        }),
        ..TerminalLook::default()
    };
    let fragment = build_fragment(
        Path::new("pwsh"),
        "x",
        Path::new("a"),
        &look,
        &Colors::default(),
    );
    let profile = &fragment["profiles"][0];
    assert_eq!(profile["backgroundImageOpacity"], 0.5);
    assert_eq!(profile["opacity"], 70);
    assert_eq!(profile["useAcrylic"], false);
    assert_eq!(profile["font"]["face"], "Fira Code");
    assert_eq!(profile["font"]["size"], 14);
    assert_eq!(profile["colorScheme"], "Claude");
    let scheme = &fragment["schemes"][0];
    assert_eq!(scheme["name"], "Claude");
    assert_eq!(scheme["background"], "#010203");
    assert_eq!(scheme["cursorColor"], "#070809");
    assert_eq!(scheme["brightWhite"], "#FFFFFF");
    assert_eq!(scheme["red"], "#FF0000");
}

#[test]
fn derived_scheme_matches_synthwave() {
    let derived = derive_scheme(&builtin_skin().colors);
    let fragment = build_fragment(
        Path::new("pwsh"),
        "x",
        Path::new("a"),
        &TerminalLook::default(),
        &builtin_skin().colors,
    );
    let scheme = &fragment["schemes"][0];
    assert_eq!(derived.background, Rgb(26, 21, 40));
    assert_eq!(scheme["background"], "#1A1528");
    assert_eq!(scheme["foreground"], "#E8E3F5");
    assert_eq!(scheme["cursorColor"], "#FF2A6D");
    assert_eq!(scheme["selectionBackground"], "#495495");
    assert_eq!(scheme["purple"], "#B967FF");
    assert_eq!(scheme["cyan"], "#36F9F6");
    assert_eq!(scheme["brightBlack"], "#848BBD");
    assert_eq!(scheme["brightRed"], "#FF2A6D");
}

#[test]
fn derived_scheme_follows_the_skin_colors() {
    let colors = Colors {
        background: Rgb(1, 1, 1),
        accent: Rgb(9, 9, 9),
        ..Colors::default()
    };
    let derived = derive_scheme(&colors);
    assert_eq!(derived.background, Rgb(1, 1, 1));
    assert_eq!(derived.cursor, Rgb(9, 9, 9));
    assert_eq!(derived.bright_red, Rgb(9, 9, 9));
}

#[test]
fn skin_pictures_replace_the_bundled_ones() {
    let dir = tempdir().unwrap();
    let mut skin = builtin_skin();
    skin.terminal.icon = Some("i.png".to_string());
    let picture = crate::skin::test_png::encode_solid(2, 2, [1, 2, 3, 255]);
    skin.images.insert("i.png".to_string(), picture.clone());
    write_assets_for(dir.path(), &skin).unwrap();
    assert_eq!(std::fs::read(dir.path().join("icon.png")).unwrap(), picture);
    assert_eq!(
        std::fs::read(dir.path().join("bg.png")).unwrap(),
        include_bytes!("../../assets/bg.png")
    );
}
