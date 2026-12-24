use toml::{Table, Value};

use super::doc::{EditorDoc, preview_skin, read_value, save_doc, set_value};
use super::start::{StartingPoint, open_doc};
use crate::skin::test_png::encode_solid;
use crate::skin::{
    Field, FieldKind, find_builtin_skin_bytes, list_builtin_skins, list_fields, list_layer_fields,
    load_skin_package, load_skin_package_bytes,
};

fn find_field(path: &str) -> Field {
    *list_fields()
        .iter()
        .find(|field| field.path == path)
        .unwrap()
}

fn open_blank(launcher: &std::path::Path) -> EditorDoc {
    open_doc(StartingPoint::Blank, "mine", launcher, "synthwave").unwrap()
}

fn read_layer_count(doc: &EditorDoc) -> usize {
    doc.table["layer"].as_array().unwrap().len()
}

#[test]
fn bad_values_keep_the_old_value() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    let color = find_field("colors.accent");
    let choice = list_layer_fields("image")
        .iter()
        .find(|field| field.path == "anchor")
        .copied()
        .unwrap();
    let before = read_value(&doc, "colors.accent");
    for input in ["#12345", "12345G", ""] {
        let error = set_value(&mut doc, &color, input).unwrap_err();
        assert_eq!(error, "Not a color. Write it like #FF2A6D.");
        assert_eq!(read_value(&doc, "colors.accent"), before);
    }
    let error = set_value(&mut doc, &choice, "x").unwrap_err();
    assert!(error.starts_with("Pick one of "));
    assert!(!doc.is_dirty);
}

#[test]
fn numbers_clamp_and_snap_instead_of_failing() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    let size = find_field("logo.size");
    set_value(&mut doc, &size, "99").unwrap();
    assert_eq!(read_value(&doc, "logo.size"), Some(Value::Integer(20)));
    let horizon = find_field("scene.horizon");
    set_value(&mut doc, &horizon, "0.337").unwrap();
    assert_eq!(read_value(&doc, "scene.horizon"), Some(Value::Float(0.34)));
    assert_eq!(
        set_value(&mut doc, &size, "abc").unwrap_err(),
        "Not a number."
    );
    assert!(doc.is_dirty);
}

#[test]
fn set_then_save_round_trips() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    set_value(&mut doc, &find_field("colors.accent"), "#aa00bb").unwrap();
    assert!(doc.is_dirty);
    let path = save_doc(&mut doc, launcher.path()).unwrap();
    assert!(!doc.is_dirty);
    assert_eq!(path, launcher.path().join("skins").join("mine.cclskin"));
    let (skin, _) = load_skin_package(&path).unwrap();
    assert_eq!(skin.colors.accent, crate::color::Rgb(0xAA, 0x00, 0xBB));
    let (preview, _) = preview_skin(&doc);
    assert_eq!(preview.colors.accent, skin.colors.accent);
}

#[test]
fn open_doc_starting_points() {
    let launcher = tempfile::tempdir().unwrap();
    let blank = open_blank(launcher.path());
    assert_eq!(read_layer_count(&blank), 1);
    assert_eq!(blank.table["layer"][0]["type"].as_str(), Some("sky"));
    let copy = open_doc(
        StartingPoint::CopyActive,
        "copy",
        launcher.path(),
        "synthwave",
    )
    .unwrap();
    let packed = String::from_utf8_lossy(find_builtin_skin_bytes("synthwave").unwrap());
    let mut expected = packed.parse::<Table>().unwrap();
    expected.remove("images");
    expected.insert("name".to_string(), Value::String("copy".to_string()));
    assert_eq!(copy.table, expected);
    for (name, _) in list_builtin_skins() {
        let doc = open_doc(
            StartingPoint::Builtin(name.to_string()),
            "fromone",
            launcher.path(),
            "synthwave",
        )
        .unwrap();
        assert!(!doc.table.contains_key("images"));
        assert!(!doc.is_dirty);
    }
    let unknown = open_doc(
        StartingPoint::Builtin("nope".into()),
        "x",
        launcher.path(),
        "synthwave",
    );
    assert!(unknown.is_err());
    let mut saved = blank;
    save_doc(&mut saved, launcher.path()).unwrap();
    let clash = open_doc(StartingPoint::Blank, "mine", launcher.path(), "synthwave");
    assert!(clash.unwrap_err().ends_with("already exists"));
    let bad = open_doc(StartingPoint::Blank, "a/b", launcher.path(), "synthwave");
    assert!(bad.unwrap_err().contains("not a valid skin name"));
}

#[test]
fn copy_active_packs_a_folder_skin_with_its_pictures() {
    let launcher = tempfile::tempdir().unwrap();
    let folder = launcher.path().join("skins").join("folderskin");
    std::fs::create_dir_all(&folder).unwrap();
    let picture = encode_solid(2, 2, [255, 0, 0, 255]);
    std::fs::write(folder.join("ship.png"), &picture).unwrap();
    let text = "name = \"Folder\"\n[[layer]]\ntype = \"sky\"\ncolors = [\"#111111\"]\n\n[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\n";
    std::fs::write(folder.join("skin.toml"), text).unwrap();
    let mut doc = open_doc(
        StartingPoint::CopyActive,
        "copy",
        launcher.path(),
        "folderskin",
    )
    .unwrap();
    assert_eq!(doc.images.get("ship.png"), Some(&picture));
    assert_eq!(doc.table["name"].as_str(), Some("copy"));
    let path = save_doc(&mut doc, launcher.path()).unwrap();
    let bytes = std::fs::read(path).unwrap();
    let (skin, issues) = load_skin_package_bytes(&bytes).unwrap();
    assert_eq!(skin.images.get("ship.png"), Some(&picture));
    assert!(issues.iter().all(|issue| !issue.path.contains("layer")));
}

fn find_valid_input(kind: &FieldKind) -> Option<String> {
    match kind {
        FieldKind::Color => Some("#112233".to_string()),
        FieldKind::ColorList { min, .. } => Some(["#112233"].repeat(*min.max(&1)).join(",")),
        FieldKind::Text { .. } => Some("x".to_string()),
        FieldKind::Number { min, .. } => Some(min.to_string()),
        FieldKind::NumberPair { .. } => Some("1, 2".to_string()),
        FieldKind::Peaks => Some("0.1 0.2, 0.5 0.6".to_string()),
        FieldKind::Choice(options) => options.first().map(|option| option.to_string()),
        FieldKind::Switch => Some("true".to_string()),
        FieldKind::Glyph => Some("*".to_string()),
        FieldKind::GlyphList => Some("a, b".to_string()),
        FieldKind::Image | FieldKind::Layers => None,
    }
}

fn check_field(doc: &mut EditorDoc, field: &Field) {
    match find_valid_input(&field.kind) {
        Some(input) => {
            let result = set_value(doc, field, &input);
            assert!(
                result.is_ok(),
                "{} rejected {input}: {result:?}",
                field.path
            );
            assert!(read_value(doc, field.path).is_some(), "{}", field.path);
        }
        None => {
            let error = set_value(doc, field, "anything").unwrap_err();
            assert!(!error.is_empty(), "{}", field.path);
        }
    }
}

#[test]
fn set_value_handles_every_field_kind() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    for field in list_fields() {
        check_field(&mut doc, field);
    }
    for layer_type in crate::skin::LAYER_TYPE_NAMES {
        let mut layer = Table::new();
        layer.insert("type".to_string(), Value::String(layer_type.to_string()));
        doc.table
            .get_mut("layer")
            .and_then(Value::as_array_mut)
            .unwrap()
            .push(Value::Table(layer));
        let index = read_layer_count(&doc) - 1;
        for field in list_layer_fields(layer_type) {
            let path = Box::leak(format!("layers.{index}.{}", field.path).into_boxed_str());
            check_field(&mut doc, &Field { path, ..*field });
        }
    }
}

#[test]
fn list_inputs_follow_the_loader_limits() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    let spinner = find_field("glyphs.spinner");
    assert!(set_value(&mut doc, &spinner, "").is_err());
    assert!(set_value(&mut doc, &spinner, "ab, c").is_err());
    set_value(&mut doc, &spinner, "a b,c").unwrap();
    assert_eq!(
        read_value(&doc, "glyphs.spinner")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let peaks = list_layer_fields("mountains")[1];
    doc.table
        .get_mut("layer")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(toml::toml! { type = "mountains" }.into());
    let field = Field {
        path: "layers.1.peaks",
        ..peaks
    };
    assert!(set_value(&mut doc, &field, "0.1 0.2 0.3").is_err());
    set_value(&mut doc, &field, "2, 0.5").unwrap();
    assert_eq!(
        read_value(&doc, "layers.1.peaks").unwrap().to_string(),
        "[[1.0, 0.5]]"
    );
}
