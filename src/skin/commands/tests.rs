use std::fs;
use std::path::Path;

use super::*;
use crate::skin::check_skin;
use crate::skin::test_png::encode_solid;
use crate::skin::{builtin_skin, load_skin, load_skin_package};

fn write_skin(launcher: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let folder = launcher.join("skins").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), text).unwrap();
    folder
}

fn run_check(name: &str, launcher: &Path) -> (i32, String) {
    let mut out = Vec::new();
    let code = check_skin(name, launcher, &mut out);
    (code, String::from_utf8(out).unwrap())
}

const IMAGE_LAYER: &str = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\n";

#[test]
fn new_skin_writes_the_default_as_a_file() {
    let launcher = tempfile::tempdir().unwrap();
    let package = new_skin("mine", launcher.path()).unwrap();
    assert_eq!(package, launcher.path().join("skins").join("mine.cclskin"));
    let (skin, issues) = load_skin_package(&package).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    assert!(skin.images.contains_key("logo.png"));
}

#[test]
fn new_skin_refuses_existing_and_bad_names() {
    let launcher = tempfile::tempdir().unwrap();
    assert!(new_skin("mine", launcher.path()).is_ok());
    assert!(new_skin("mine", launcher.path()).is_err());
    for name in [
        "../x",
        "a/b",
        "a\\b",
        "",
        "has space",
        "dot.dot",
        &"n".repeat(41),
    ] {
        assert!(new_skin(name, launcher.path()).is_err(), "{name}");
    }
    assert!(new_skin("ok_name-2", launcher.path()).is_ok());
}

#[test]
fn check_names_a_missing_image_and_still_loads() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "gappy", IMAGE_LAYER);
    let (code, text) = run_check("gappy", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("ship.png"), "{text}");
}

#[test]
fn check_exits_nonzero_when_the_skin_cannot_load() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "broken", "name = [");
    let (code, text) = run_check("broken", launcher.path());
    assert_eq!(code, 1);
    assert!(text.contains("not valid TOML"), "{text}");
    let (code, text) = run_check("nope", launcher.path());
    assert_eq!(code, 1);
    assert!(text.contains("nope"), "{text}");
}

#[test]
fn check_warns_on_big_image() {
    let launcher = tempfile::tempdir().unwrap();
    let folder = write_skin(launcher.path(), "big", IMAGE_LAYER);
    fs::write(
        folder.join("ship.png"),
        encode_solid(600, 300, [9, 9, 9, 255]),
    )
    .unwrap();
    let (code, text) = run_check("big", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("ship.png"), "{text}");
    assert!(text.contains("600x300"), "{text}");
    assert!(text.contains("larger than the screen"), "{text}");
}

#[test]
fn check_reports_sizes_colors_and_three_previews() {
    let launcher = tempfile::tempdir().unwrap();
    let (code, text) = run_check("synthwave", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("logo.png"), "{text}");
    for mode in ["truecolor", "256 colors", "16 colors"] {
        assert!(text.contains(mode), "{mode}: {text}");
    }
    assert!(text.contains("\x1b["), "{text}");
    assert!(!text.contains("larger than the screen"), "{text}");
}

#[test]
fn check_counts_frames_and_colors() {
    let launcher = tempfile::tempdir().unwrap();
    let layer = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\nframes = 2\n";
    let folder = write_skin(launcher.path(), "anim", layer);
    fs::write(folder.join("ship.png"), encode_solid(8, 4, [1, 2, 3, 255])).unwrap();
    let (_, text) = run_check("anim", launcher.path());
    assert!(text.contains("4x4"), "{text}");
    assert!(text.contains("2 frames"), "{text}");
    assert!(text.contains("1 color"), "{text}");
}

#[test]
fn folder_overrides_builtin() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "synthwave", "[text]\nbrand = \"X\"");
    let (skin, issues) = load_skin("synthwave", launcher.path());
    assert_eq!(skin.text.brand, "X");
    assert!(issues.is_empty());
}

#[test]
fn list_puts_builtin_first_then_sorted_folders() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "zeta", "author = \"Z\"");
    write_skin(launcher.path(), "alpha", "");
    fs::create_dir_all(launcher.path().join("skins").join("no-toml")).unwrap();
    let entries = list_skins(launcher.path());
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "synthwave",
            "bubblegum",
            "bubblegum-dark",
            "voyage",
            "medieval",
            "alpha",
            "zeta"
        ]
    );
    assert!(entries[0].builtin);
    assert_eq!(entries[0].author, builtin_skin().author);
    assert_eq!(entries[6].author, "Z");
    assert!(!entries[6].builtin);
}

#[test]
fn list_shows_an_overriding_folder_once() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "synthwave", "author = \"Me\"");
    let entries = list_skins(launcher.path());
    assert_eq!(entries.len(), list_builtin_skins().len());
    assert_eq!(entries[0].name, "synthwave");
    assert_eq!(entries[0].author, "Me");
    assert!(!entries[0].builtin);
}

#[test]
fn list_keeps_broken_skins_with_their_issues() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "broken", "name = [");
    let entries = list_skins(launcher.path());
    let builtin_count = list_builtin_skins().len();
    assert_eq!(entries.len(), builtin_count + 1);
    assert_eq!(entries[builtin_count].name, "broken");
    assert!(
        entries[builtin_count].issues[0]
            .message
            .contains("not valid TOML")
    );
}

#[test]
fn list_scans_at_most_200_folders() {
    let launcher = tempfile::tempdir().unwrap();
    for index in 0..210 {
        write_skin(launcher.path(), &format!("s{index:03}"), "");
    }
    assert_eq!(
        list_skins(launcher.path()).len(),
        list_builtin_skins().len() + 200
    );
}

#[test]
fn check_warns_about_title_characters_without_a_glyph() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "odd", "[text]\ntitle = \"Hi @ there #\"");
    let (code, text) = run_check("odd", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("draw as blanks"), "{text}");
    assert!(text.contains('@') && text.contains('#'), "{text}");
    let (_, clean) = run_check("synthwave", launcher.path());
    assert!(!clean.contains("draw as blanks"), "{clean}");
}

#[test]
fn check_says_a_bad_logo_falls_back_to_the_builtin_logo() {
    let launcher = tempfile::tempdir().unwrap();
    write_skin(launcher.path(), "nologo", "[logo]\nfile = \"gone.png\"");
    let (code, text) = run_check("nologo", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("built-in logo"), "{text}");
    assert!(!text.contains("will be skipped"), "{text}");
}

#[test]
fn new_skin_refuses_windows_device_names() {
    let launcher = tempfile::tempdir().unwrap();
    for name in ["con", "NUL", "Aux", "prn", "com1", "COM9", "lpt1", "Lpt9"] {
        assert!(new_skin(name, launcher.path()).is_err(), "{name}");
    }
    assert!(new_skin("com10", launcher.path()).is_ok());
    assert!(new_skin("console", launcher.path()).is_ok());
}

#[test]
fn list_filters_before_it_truncates() {
    let launcher = tempfile::tempdir().unwrap();
    for index in 0..5 {
        fs::create_dir_all(
            launcher
                .path()
                .join("skins")
                .join(format!("a-stray{index}")),
        )
        .unwrap();
    }
    for index in 0..205 {
        write_skin(launcher.path(), &format!("s{index:03}"), "");
    }
    let entries = list_skins(launcher.path());
    let builtin_count = list_builtin_skins().len();
    assert_eq!(entries.len(), builtin_count + 200);
    assert_eq!(entries[builtin_count].name, "s000");
    assert_eq!(entries[builtin_count + 199].name, "s199");
}

#[test]
fn check_reports_unusable_terminal_pictures() {
    let launcher = tempfile::tempdir().unwrap();
    let folder = write_skin(
        launcher.path(),
        "term",
        "[terminal]\nicon = \"icon.png\"\nbackground = \"bg.png\"\n",
    );
    fs::write(folder.join("icon.png"), "just words").unwrap();
    fs::write(folder.join("bg.png"), encode_solid(2, 2, [1, 2, 3, 255])).unwrap();
    let (code, text) = run_check("term", launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("terminal.icon is not a PNG file"), "{text}");
    assert!(!text.contains("terminal.background"), "{text}");
}
