use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::base64::{decode_base64, encode_base64};
use super::file::{load_skin_package, write_skin_package};
use super::test_png::encode_rgba;
use super::{
    ImageSet, SkinIssue, check_skin, list_skins, read_skin_package_summary, try_load_skin,
};
use crate::term::ColorMode;

const SKIN_TEXT: &str = "name = \"Round\"\n\n[colors]\naccent = \"#112233\"\n\n[logo]\nfile = \"logo.png\"\n\n[[layer]]\ntype = \"image\"\nfile = \"art.png\"\n";

#[test]
fn base64_round_trips_and_rejects_garbage() {
    for bytes in [&b""[..], b"f", b"fo", b"foo", &[0u8, 255, 128, 7][..]] {
        assert_eq!(decode_base64(&encode_base64(bytes)).unwrap(), bytes);
    }
    assert_eq!(encode_base64(b"foo"), "Zm9v");
    assert_eq!(decode_base64("Zm9v\nYmFy").unwrap(), b"foobar");
    assert!(decode_base64("Zm9").is_err());
    assert!(decode_base64("Zm9v!").is_err());
    assert!(decode_base64("Zm=v").is_err());
    assert!(decode_base64("Zg==Zm9v").is_err());
}

#[test]
fn package_round_trips_against_the_folder_skin() {
    let launcher = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let folder = launcher.path().join("skins").join("round");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), SKIN_TEXT).unwrap();
    let logo = encode_rgba(2, 2, &[200; 16]);
    let art = encode_rgba(4, 2, &[90; 32]);
    fs::write(folder.join("logo.png"), &logo).unwrap();
    fs::write(folder.join("art.png"), &art).unwrap();
    let images = BTreeMap::from([("logo.png".to_string(), logo), ("art.png".to_string(), art)]);
    let package = launcher.path().join("skins").join("packed.cclskin");
    write_skin_package(&package, SKIN_TEXT, &images).unwrap();

    let (from_folder, folder_issues) = try_load_skin("round", launcher.path()).unwrap();
    let (from_package, package_issues) = try_load_skin("packed", launcher.path()).unwrap();
    assert!(folder_issues.is_empty());
    assert!(package_issues.is_empty());
    assert_eq!(from_package.images, images);
    assert_eq!(from_package.colors, from_folder.colors);
    assert_eq!(from_package.layers, from_folder.layers);

    let (folder_set, _) = ImageSet::load(&from_folder, ColorMode::TrueColor, 34, 8, cache.path());
    let (package_set, _) = ImageSet::load(&from_package, ColorMode::TrueColor, 34, 8, cache.path());
    let sizes = |set: &ImageSet| {
        let layer = set.layers[0].as_ref().unwrap();
        let logo = set.logo.as_ref().unwrap();
        (layer.w, layer.h, logo.w, logo.h)
    };
    assert_eq!(sizes(&package_set), sizes(&folder_set));
}

#[test]
fn broken_embedded_images_become_issues() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.cclskin");
    let text = "name = \"Bad\"\n\n[[layer]]\ntype = \"image\"\nfile = \"missing.png\"\n\n[images]\n\"a.png\" = \"!!!\"\n";
    fs::write(&path, text).unwrap();
    let (skin, issues) = load_skin_package(&path).unwrap();
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(skin.layers.is_empty());
    assert!(skin.images.is_empty());
}

#[test]
fn oversize_package_loads_with_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.cclskin");
    let text = format!("name = \"Big\"\n# {}\n", "x".repeat(48 * 1024 * 1024));
    fs::write(&path, text).unwrap();
    let (skin, issues) = load_skin_package(&path).unwrap();
    assert_eq!(skin.name, "Big");
    assert!(
        issues
            .iter()
            .any(|found| found.message.contains("over 48 MB")),
        "{issues:?}"
    );
    let (_, summary) = read_skin_package_summary(&path).unwrap();
    assert!(
        summary
            .iter()
            .any(|found| found.message.contains("over 48 MB"))
    );
}

fn write_package_file(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn load_package_images(text: &str, header: bool) -> (ImageSet, Vec<SkinIssue>) {
    let dir = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let path = write_package_file(dir.path(), "p.cclskin", text);
    let (skin, mut issues) = load_skin_package(&path).unwrap();
    let (set, found) = match header {
        true => ImageSet::load_for_header(&skin, ColorMode::TrueColor, 34, 8, cache.path()),
        false => ImageSet::load(&skin, ColorMode::TrueColor, 34, 8, cache.path()),
    };
    issues.extend(found);
    (set, issues)
}

#[test]
fn non_png_embedded_bytes_become_an_issue() {
    let logo = encode_rgba(2, 2, &[9; 16]);
    let text = format!(
        "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\n\n[images]\n\"a.png\" = \"{}\"\n\"logo.png\" = \"{}\"\n",
        encode_base64(b"hello"),
        encode_base64(&logo)
    );
    let (set, issues) = load_package_images(&text, false);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(set.layers[0].is_none());
}

#[test]
fn missing_header_and_title_pictures_are_reported() {
    let png = encode_rgba(2, 2, &[9; 16]);
    let text = format!(
        "[header]\nimage = \"h.png\"\n\n[text]\ntitle_image = \"t.png\"\n\n[images]\n\"other.png\" = \"{}\"\n",
        encode_base64(&png)
    );
    let (set, issues) = load_package_images(&text, true);
    let paths: Vec<&str> = issues.iter().map(|found| found.path.as_str()).collect();
    assert!(paths.contains(&"header.image"), "{paths:?}");
    assert!(paths.contains(&"text.title_image"), "{paths:?}");
    assert!(set.header.is_none() && set.title.is_none());
}

#[test]
fn missing_logo_picture_is_reported_and_checked() {
    let png = encode_rgba(2, 2, &[9; 16]);
    let launcher = tempfile::tempdir().unwrap();
    let skins = launcher.path().join("skins");
    fs::create_dir_all(&skins).unwrap();
    let images = BTreeMap::from([("other.png".to_string(), png)]);
    write_skin_package(
        &skins.join("nologo.cclskin"),
        "name = \"N\"\n\n[logo]\nfile = \"logo.png\"\n",
        &images,
    )
    .unwrap();
    let (skin, _) = try_load_skin("nologo", launcher.path()).unwrap();
    let cache = tempfile::tempdir().unwrap();
    let (_, issues) = ImageSet::load(&skin, ColorMode::TrueColor, 34, 8, cache.path());
    assert!(issues.iter().any(|found| found.path == "logo.file"));
    let mut out = Vec::new();
    check_skin("nologo", launcher.path(), &mut out);
    let report = String::from_utf8(out).unwrap();
    assert!(report.contains("not in [images]"), "{report}");
}

#[test]
fn writing_a_package_refuses_text_that_has_an_images_table() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.cclskin");
    let refused = write_skin_package(&path, "name = \"X\"\n[images]\n", &BTreeMap::new());
    assert!(refused.unwrap_err().contains("[images]"));
    assert!(!path.exists());
}

#[test]
fn a_name_that_is_both_file_and_folder_is_listed_once() {
    let launcher = tempfile::tempdir().unwrap();
    let skins = launcher.path().join("skins");
    fs::create_dir_all(skins.join("twin")).unwrap();
    fs::write(skins.join("twin").join("skin.toml"), "name = \"Folder\"").unwrap();
    write_skin_package(
        &skins.join("twin.cclskin"),
        "name = \"File\"",
        &BTreeMap::new(),
    )
    .unwrap();
    let listed = list_skins(launcher.path());
    let twins = listed.iter().filter(|entry| entry.name == "twin").count();
    assert_eq!(twins, 1);
}

#[test]
fn listing_a_package_does_not_decode_its_pictures() {
    let launcher = tempfile::tempdir().unwrap();
    let skins = launcher.path().join("skins");
    fs::create_dir_all(&skins).unwrap();
    let text = "name = \"Light\"\nauthor = \"Me\"\n\n[images]\n\"a.png\" = \"!!!\"\n";
    fs::write(skins.join("light.cclskin"), text).unwrap();
    let listed = list_skins(launcher.path());
    let entry = listed.iter().find(|entry| entry.name == "light").unwrap();
    assert_eq!(entry.author, "Me");
    assert!(entry.issues.is_empty(), "{:?}", entry.issues);
}
