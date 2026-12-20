use std::collections::BTreeMap;
use std::fs;
use std::fs::File;

use super::base64::{decode_base64, encode_base64};
use super::file::{load_skin_package, write_skin_package};
use super::test_png::encode_rgba;
use super::{ImageSet, try_load_skin};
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
fn oversize_package_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big.cclskin");
    File::create(&path)
        .unwrap()
        .set_len(48 * 1024 * 1024 + 1)
        .unwrap();
    let refused = load_skin_package(&path).unwrap_err();
    assert!(refused.message.contains("48 MB"), "{}", refused.message);
}
