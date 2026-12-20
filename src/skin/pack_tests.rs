use std::fs;
use std::path::Path;

use super::test_png::encode_solid;
use super::{check_skin, new_skin, pack_skin, try_load_skin, unpack_skin, use_skin};
use crate::settings::Settings;

const SKIN_TEXT: &str = "name = \"Round\"\n\n[colors]\naccent = \"#112233\"\n\n[logo]\nfile = \"logo.png\"\n\n[[layer]]\ntype = \"image\"\nfile = \"art.png\"\n";

fn write_folder_skin(launcher: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let folder = launcher.join("skins").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), text).unwrap();
    folder
}

fn run_check(target: &str, launcher: &Path) -> (i32, String) {
    let mut out = Vec::new();
    let code = check_skin(target, launcher, &mut out);
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn file_beats_folder_and_unpack_refuses() {
    let launcher = tempfile::tempdir().unwrap();
    write_folder_skin(launcher.path(), "a", "[colors]\naccent = \"#010101\"\n");
    let skins = launcher.path().join("skins");
    fs::write(skins.join("a.cclskin"), "[colors]\naccent = \"#020202\"\n").unwrap();
    let (skin, _) = try_load_skin("a", launcher.path()).unwrap();
    assert_eq!(skin.colors.accent.0, 2);
    let (_, text) = run_check("a", launcher.path());
    assert!(text.contains("both a file and a folder"), "{text}");
    let refused = unpack_skin("a", launcher.path(), false).unwrap_err();
    assert!(refused.contains("already exists"), "{refused}");
    let unpacked = unpack_skin("a", launcher.path(), true).unwrap();
    assert_eq!(unpacked, skins.join("a"));
    let text = fs::read_to_string(unpacked.join("skin.toml")).unwrap();
    assert!(text.contains("#020202"), "{text}");
}

#[test]
fn pack_then_unpack_round_trips_referenced_pictures_and_skips_the_rest() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let folder = source.path().join("round");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), SKIN_TEXT).unwrap();
    let logo = encode_solid(2, 2, [200, 1, 2, 255]);
    let art = encode_solid(4, 2, [9, 8, 7, 255]);
    fs::write(folder.join("logo.png"), &logo).unwrap();
    fs::write(folder.join("art.png"), &art).unwrap();
    fs::write(folder.join("notes.txt"), b"not referenced").unwrap();
    let package = pack_skin(&folder, launcher.path(), false).unwrap();
    assert_eq!(package, launcher.path().join("skins").join("round.cclskin"));
    let (skin, issues) = try_load_skin("round", launcher.path()).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(skin.images.len(), 2);
    let target = unpack_skin("round", launcher.path(), false).unwrap();
    assert_eq!(fs::read(target.join("logo.png")).unwrap(), logo);
    assert_eq!(fs::read(target.join("art.png")).unwrap(), art);
    assert!(!target.join("notes.txt").exists());
    let text = fs::read_to_string(target.join("skin.toml")).unwrap();
    assert!(!text.contains("[images]"), "{text}");
    assert!(text.contains("Round"), "{text}");
}

#[test]
fn pack_refuses_an_existing_package_unless_overwriting() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let folder = source.path().join("plain");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), "name = \"One\"\n").unwrap();
    pack_skin(&folder, launcher.path(), false).unwrap();
    let refused = pack_skin(&folder, launcher.path(), false).unwrap_err();
    assert!(refused.contains("already exists"), "{refused}");
    fs::write(folder.join("skin.toml"), "name = \"Two\"\n").unwrap();
    pack_skin(&folder, launcher.path(), true).unwrap();
    let (skin, _) = try_load_skin("plain", launcher.path()).unwrap();
    assert_eq!(skin.name, "Two");
}

#[test]
fn pack_fails_cleanly_and_leaves_no_files() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let missing = source.path().join("gappy");
    fs::create_dir_all(&missing).unwrap();
    fs::write(missing.join("skin.toml"), SKIN_TEXT).unwrap();
    fs::write(missing.join("logo.png"), encode_solid(2, 2, [1, 1, 1, 255])).unwrap();
    let error = pack_skin(&missing, launcher.path(), false).unwrap_err();
    assert!(error.contains("art.png"), "{error}");
    let broken = source.path().join("broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("skin.toml"), "name = [").unwrap();
    assert!(pack_skin(&broken, launcher.path(), false).is_err());
    let left: Vec<_> = fs::read_dir(launcher.path().join("skins"))
        .map(|listing| listing.flatten().collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn use_skin_needs_a_real_skin_and_saves_the_choice() {
    let launcher = tempfile::tempdir().unwrap();
    let claude = tempfile::tempdir().unwrap();
    let missing = use_skin("nope", launcher.path(), claude.path()).unwrap_err();
    assert!(missing.contains("no skin named"), "{missing}");
    write_folder_skin(launcher.path(), "mine", "name = \"Mine\"\n");
    use_skin("mine", launcher.path(), claude.path()).unwrap();
    assert_eq!(Settings::load(launcher.path(), claude.path()).skin, "mine");
}

#[test]
fn new_skin_writes_a_package_that_loads_and_unpacks() {
    let launcher = tempfile::tempdir().unwrap();
    let path = new_skin("mine", launcher.path()).unwrap();
    assert_eq!(path, launcher.path().join("skins").join("mine.cclskin"));
    let (skin, issues) = try_load_skin("mine", launcher.path()).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    assert!(skin.images.contains_key("logo.png"));
    assert!(new_skin("mine", launcher.path()).is_err());
    let folder = unpack_skin("mine", launcher.path(), false).unwrap();
    assert!(folder.join("skin.toml").is_file());
    assert!(folder.join("logo.png").is_file());
}

#[test]
fn check_takes_a_package_file_or_a_folder_path() {
    let launcher = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let folder = elsewhere.path().join("loose");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), "name = \"Loose\"\n").unwrap();
    let (code, text) = run_check(folder.to_str().unwrap(), launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("Loose"), "{text}");
    let package = elsewhere.path().join("boxed.cclskin");
    fs::write(&package, "name = \"Boxed\"\n").unwrap();
    let (code, text) = run_check(package.to_str().unwrap(), launcher.path());
    assert_eq!(code, 0);
    assert!(text.contains("Boxed"), "{text}");
}
