use std::fs;
use std::path::Path;

use super::pack::replace_folder;
use super::pack::use_skin_with;
use super::test_png::encode_solid;
use super::{check_skin, new_skin, pack_skin, try_load_skin, unpack_skin};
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
    let local = tempfile::tempdir().unwrap();
    let local_path = Some(local.path());
    let missing = use_skin_with("nope", launcher.path(), claude.path(), local_path).unwrap_err();
    assert!(missing.contains("no skin named"), "{missing}");
    write_folder_skin(launcher.path(), "mine", "name = \"Mine\"\n");
    use_skin_with("mine", launcher.path(), claude.path(), local_path).unwrap();
    assert_eq!(Settings::load(launcher.path(), claude.path()).skin, "mine");
    assert!(launcher.path().join("applied-skin.txt").is_file());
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

#[test]
fn a_failed_forced_replace_restores_the_old_folder() {
    let launcher = tempfile::tempdir().unwrap();
    let target = write_folder_skin(launcher.path(), "keep", "name = \"Mine\"\n");
    let missing_temp = launcher.path().join("skins").join("no-such-temp");
    assert!(replace_folder(&missing_temp, &target).is_err());
    let text = fs::read_to_string(target.join("skin.toml")).unwrap();
    assert!(text.contains("Mine"), "{text}");
    assert!(!launcher.path().join("skins").join("keep.backup").exists());
}

#[test]
fn a_forced_replace_swaps_the_folder_and_drops_the_backup() {
    let launcher = tempfile::tempdir().unwrap();
    let target = write_folder_skin(launcher.path(), "swap", "name = \"Old\"\n");
    let temp = write_folder_skin(launcher.path(), "swap.unpacking", "name = \"New\"\n");
    replace_folder(&temp, &target).unwrap();
    let text = fs::read_to_string(target.join("skin.toml")).unwrap();
    assert!(text.contains("New"), "{text}");
    assert!(!temp.exists());
    assert!(!launcher.path().join("skins").join("swap.backup").exists());
}

#[test]
fn unpack_errs_on_a_missing_package_and_refuses_bad_names() {
    let launcher = tempfile::tempdir().unwrap();
    let missing = unpack_skin("ghost", launcher.path(), false).unwrap_err();
    assert!(missing.contains("no skin file named"), "{missing}");
    for name in ["../x", "a/b", "", "has space"] {
        assert!(unpack_skin(name, launcher.path(), true).is_err(), "{name}");
    }
    assert!(!launcher.path().join("skins").exists());
    assert_eq!(fs::read_dir(launcher.path()).unwrap().count(), 0);
}

#[test]
fn pack_removes_a_package_that_fails_validation() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let folder = source.path().join("huge");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("skin.toml"),
        "[[layer]]\ntype = \"image\"\nfile = \"art.png\"\n",
    )
    .unwrap();
    fs::write(folder.join("art.png"), vec![0u8; 37 * 1024 * 1024]).unwrap();
    let error = pack_skin(&folder, launcher.path(), false).unwrap_err();
    assert!(error.contains("limit"), "{error}");
    let left: Vec<_> = fs::read_dir(launcher.path().join("skins"))
        .unwrap()
        .flatten()
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn pack_requires_an_explicit_logo_but_skips_the_default_one() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let folder = source.path().join("typo");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), "[logo]\nfile = \"lgo.png\"\n").unwrap();
    let error = pack_skin(&folder, launcher.path(), false).unwrap_err();
    assert!(error.contains("lgo.png"), "{error}");
    fs::write(folder.join("skin.toml"), "name = \"Plain\"\n").unwrap();
    assert!(pack_skin(&folder, launcher.path(), false).is_ok());
}

#[test]
fn a_folder_in_the_working_directory_does_not_hijack_a_skin_name() {
    let launcher = tempfile::tempdir().unwrap();
    let (code, text) = run_check("src", launcher.path());
    assert_eq!(code, 1);
    assert!(text.contains("no skin named"), "{text}");
}

#[test]
fn pack_carries_the_terminal_pictures() {
    let source = tempfile::tempdir().unwrap();
    let launcher = tempfile::tempdir().unwrap();
    let folder = source.path().join("term");
    fs::create_dir_all(&folder).unwrap();
    let text = "[terminal]\nicon = \"icon.png\"\nbackground = \"bg.png\"\n";
    fs::write(folder.join("skin.toml"), text).unwrap();
    fs::write(folder.join("icon.png"), encode_solid(2, 2, [1, 2, 3, 255])).unwrap();
    fs::write(folder.join("bg.png"), encode_solid(4, 4, [4, 5, 6, 255])).unwrap();
    pack_skin(&folder, launcher.path(), false).unwrap();
    let (skin, _) = try_load_skin("term", launcher.path()).unwrap();
    assert!(skin.images.contains_key("icon.png"));
    assert!(skin.images.contains_key("bg.png"));
}

#[test]
fn a_package_without_a_logo_checks_clean() {
    let launcher = tempfile::tempdir().unwrap();
    let text = "name = \"Plain\"\n\n[[layer]]\ntype = \"image\"\nfile = \"art.png\"\n";
    let folder = write_folder_skin(launcher.path(), "plain", text);
    fs::write(folder.join("art.png"), encode_solid(4, 2, [9, 8, 7, 255])).unwrap();
    pack_skin(&folder, launcher.path(), false).unwrap();
    fs::remove_dir_all(&folder).unwrap();
    let (code, shown) = run_check("plain", launcher.path());
    assert_eq!(code, 0, "{shown}");
    assert!(!shown.contains("is not in [images]"), "{shown}");
}

#[test]
fn a_package_with_an_explicit_logo_missing_still_warns() {
    let launcher = tempfile::tempdir().unwrap();
    let text = "name = \"Gap\"\n\n[logo]\nfile = \"logo.png\"\n\n[[layer]]\ntype = \"image\"\nfile = \"art.png\"\n";
    let images = std::collections::BTreeMap::from([(
        "art.png".to_string(),
        encode_solid(4, 2, [9, 8, 7, 255]),
    )]);
    let package = launcher.path().join("skins");
    fs::create_dir_all(&package).unwrap();
    super::file::write_skin_package(&package.join("gap.cclskin"), text, &images).unwrap();
    let (_, shown) = run_check("gap", launcher.path());
    assert!(shown.contains("is not in [images]"), "{shown}");
}

#[test]
fn an_image_key_named_skin_toml_never_overwrites_the_skin_file() {
    let launcher = tempfile::tempdir().unwrap();
    let skins = launcher.path().join("skins");
    fs::create_dir_all(&skins).unwrap();
    let images = std::collections::BTreeMap::from([("skin.toml".to_string(), b"HELLO".to_vec())]);
    super::file::write_skin_package(&skins.join("evil.cclskin"), "name = \"Evil\"\n", &images)
        .unwrap();
    let (skin, issues) = try_load_skin("evil", launcher.path()).unwrap();
    assert!(skin.images.is_empty());
    assert!(
        issues.iter().any(|found| found.path == "images.skin.toml"),
        "{issues:?}"
    );
    let target = unpack_skin("evil", launcher.path(), false).unwrap();
    let text = fs::read_to_string(target.join("skin.toml")).unwrap();
    assert!(text.contains("Evil"), "{text}");
}
