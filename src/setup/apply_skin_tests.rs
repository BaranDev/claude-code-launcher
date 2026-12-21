use std::fs;
use std::path::Path;

use tempfile::tempdir;

use super::apply_skin::*;
use super::profile::find_fragment_path;
use crate::features::settings_panel::setup_env::SetupEnv;
use crate::skin::cache::fnv1a;
use crate::skin::terminal_pictures::find_png_problem;
use crate::skin::test_png::encode_solid;
use crate::skin::{BUILTIN_SKIN_TOML, read_tab_marks};

const SKIN_TEXT: &str = "name = \"Mine\"\n\n[tab]\nyour_turn = \"*\"\n\n[terminal]\nicon = \"icon.png\"\nbackground = \"bg.png\"\nopacity = 70\n";

fn build_env(launcher: &Path, local: &Path, tools: &Path) -> SetupEnv {
    fs::write(tools.join("pwsh.exe"), b"").unwrap();
    SetupEnv {
        is_windows: true,
        home: launcher.to_path_buf(),
        local_app_data: Some(local.to_path_buf()),
        search_path: tools.as_os_str().to_os_string(),
        launcher_dir: launcher.to_path_buf(),
        claude_dir: launcher.to_path_buf(),
        current_exe: Some(tools.join("claude-launcher.exe")),
        add_to_path: Box::new(|_| Ok(())),
    }
}

fn write_skin(launcher: &Path, text: &str) {
    let folder = launcher.join("skins").join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), text).unwrap();
    fs::write(folder.join("icon.png"), encode_solid(2, 2, [1, 2, 3, 255])).unwrap();
    fs::write(folder.join("bg.png"), encode_solid(2, 2, [4, 5, 6, 255])).unwrap();
    fs::write(launcher.join("settings.toml"), "skin = \"mine\"\n").unwrap();
}

#[test]
fn apply_writes_marks_assets_and_stamp() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    let fragment = find_fragment_path(local.path());
    fs::create_dir_all(fragment.parent().unwrap()).unwrap();
    fs::write(&fragment, "{}").unwrap();
    let env = build_env(launcher.path(), local.path(), tools.path());
    assert!(needs_apply(launcher.path()));
    apply_skin_in(launcher.path(), &env).unwrap();
    assert_eq!(read_tab_marks(launcher.path()).your_turn, "*");
    let assets = launcher.path().join("assets");
    let icon = fs::read(assets.join("icon.png")).unwrap();
    assert_eq!(
        icon,
        fs::read(launcher.path().join("skins/mine/icon.png")).unwrap()
    );
    let text = fs::read_to_string(&fragment).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["profiles"][0]["opacity"], 70);
    let stamp = fs::read_to_string(launcher.path().join("applied-skin.txt")).unwrap();
    assert!(stamp.starts_with("mine\n"), "{stamp}");
    assert!(!needs_apply(launcher.path()));
}

#[test]
fn apply_leaves_the_terminal_alone_when_the_profile_is_off() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    let env = build_env(launcher.path(), local.path(), tools.path());
    apply_skin_in(launcher.path(), &env).unwrap();
    assert!(!find_fragment_path(local.path()).exists());
    assert!(!launcher.path().join("assets").exists());
    assert!(launcher.path().join("tab-marks.toml").is_file());
    assert!(launcher.path().join("applied-skin.txt").is_file());
}

#[test]
fn needs_apply_after_edit_in_place() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    let env = build_env(launcher.path(), local.path(), tools.path());
    apply_skin_in(launcher.path(), &env).unwrap();
    assert!(!needs_apply(launcher.path()));
    let edited = SKIN_TEXT.replace("opacity = 70", "opacity = 60");
    fs::write(launcher.path().join("skins/mine/skin.toml"), edited).unwrap();
    assert!(needs_apply(launcher.path()));
}

#[test]
fn needs_apply_when_the_active_skin_name_changes() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    let env = build_env(launcher.path(), local.path(), tools.path());
    apply_skin_in(launcher.path(), &env).unwrap();
    fs::write(
        launcher.path().join("settings.toml"),
        "skin = \"synthwave\"\n",
    )
    .unwrap();
    assert!(needs_apply(launcher.path()));
}

fn read_fragment_assets(launcher: &Path) -> (Vec<u8>, Vec<u8>) {
    let assets = launcher.join("assets");
    (
        fs::read(assets.join("icon.png")).unwrap(),
        fs::read(assets.join("bg.png")).unwrap(),
    )
}

fn turn_profile_on(local: &Path) {
    let fragment = find_fragment_path(local);
    fs::create_dir_all(fragment.parent().unwrap()).unwrap();
    fs::write(&fragment, "{}").unwrap();
}

#[test]
fn a_missing_picture_falls_back_to_the_bundled_one_with_a_warning() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    fs::remove_file(launcher.path().join("skins/mine/icon.png")).unwrap();
    turn_profile_on(local.path());
    let env = build_env(launcher.path(), local.path(), tools.path());
    let warnings = apply_skin_in(launcher.path(), &env).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("terminal.icon"), "{warnings:?}");
    assert!(
        warnings[0].contains("using the bundled picture"),
        "{warnings:?}"
    );
    let (icon, _) = read_fragment_assets(launcher.path());
    assert_eq!(icon, include_bytes!("../../assets/icon.png"));
}

#[test]
fn a_text_file_picture_falls_back_to_the_bundled_one_with_a_warning() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    fs::write(launcher.path().join("skins/mine/bg.png"), "just words").unwrap();
    turn_profile_on(local.path());
    let env = build_env(launcher.path(), local.path(), tools.path());
    let warnings = apply_skin_in(launcher.path(), &env).unwrap();
    assert!(warnings[0].contains("terminal.background"), "{warnings:?}");
    let (_, background) = read_fragment_assets(launcher.path());
    assert_eq!(background, include_bytes!("../../assets/bg.png"));
}

#[test]
fn an_oversized_picture_falls_back_to_the_bundled_one_with_a_warning() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    write_skin(launcher.path(), SKIN_TEXT);
    let mut huge = encode_solid(2, 2, [1, 2, 3, 255]);
    huge.resize(9 * 1024 * 1024, 0);
    fs::write(launcher.path().join("skins/mine/bg.png"), huge).unwrap();
    turn_profile_on(local.path());
    let env = build_env(launcher.path(), local.path(), tools.path());
    let warnings = apply_skin_in(launcher.path(), &env).unwrap();
    assert!(warnings[0].contains("8 MiB"), "{warnings:?}");
    let (_, background) = read_fragment_assets(launcher.path());
    assert_eq!(background, include_bytes!("../../assets/bg.png"));
}

#[test]
fn a_picture_over_the_dimension_limit_is_refused() {
    let wide = encode_solid(2049, 1, [1, 2, 3, 255]);
    let problem = find_png_problem(&wide).unwrap();
    assert!(problem.contains("2049x1"), "{problem}");
    assert!(find_png_problem(&encode_solid(2048, 1, [1, 2, 3, 255])).is_none());
}

#[test]
fn a_builtin_package_writes_its_own_terminal_pictures() {
    let launcher = tempdir().unwrap();
    let local = tempdir().unwrap();
    let tools = tempdir().unwrap();
    fs::write(launcher.path().join("settings.toml"), "skin = \"voyage\"\n").unwrap();
    turn_profile_on(local.path());
    let env = build_env(launcher.path(), local.path(), tools.path());
    let warnings = apply_skin_in(launcher.path(), &env).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let (skin, _) = crate::skin::load_skin("voyage", launcher.path());
    let (icon, background) = read_fragment_assets(launcher.path());
    assert_eq!(icon, skin.images["icon.png"]);
    assert_eq!(background, skin.images["terminal-bg.png"]);
    assert_ne!(background, include_bytes!("../../assets/bg.png"));
    let stamp = fs::read_to_string(launcher.path().join("applied-skin.txt")).unwrap();
    assert!(stamp.starts_with("voyage\n"), "{stamp}");
    assert!(!stamp.contains(&format!("{:016x}", fnv1a(BUILTIN_SKIN_TOML.as_bytes()))));
    assert!(!needs_apply(launcher.path()));
}

#[test]
fn several_warnings_are_joined_without_semicolons() {
    let warnings = vec!["first problem".to_string(), "second problem".to_string()];
    let joined = join_warnings(&warnings).unwrap();
    assert_eq!(joined, "first problem. second problem");
    assert!(!joined.contains(';'));
    assert_eq!(join_warnings(&[]), None);
}
