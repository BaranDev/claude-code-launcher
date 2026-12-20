use toml::{Table, Value};

use super::doc::{EditorDoc, save_doc};
use super::run::save_and_report;
use super::start::{StartingPoint, open_doc};
use super::state::EditorState;

fn open_blank(launcher: &std::path::Path) -> EditorDoc {
    open_doc(StartingPoint::Blank, "mine", launcher, "synthwave").unwrap()
}

fn add_image_layer(doc: &mut EditorDoc, file: &str) {
    let layer: Table = format!("type = \"image\"\nfile = \"{file}\"\n")
        .parse()
        .unwrap();
    let items = doc.table["layer"].as_array_mut().unwrap();
    items.push(Value::Table(layer));
}

#[test]
fn save_prunes_unreferenced_pictures() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    add_image_layer(&mut doc, "kept.png");
    for name in ["kept.png", "old.png"] {
        doc.images.insert(name.to_string(), vec![1, 2, 3]);
    }
    let path = save_doc(&mut doc, launcher.path()).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("\"kept.png\" ="), "{text}");
    assert!(text.contains("\"logo.png\" ="), "{text}");
    assert!(!text.contains("old.png"), "{text}");
    let names: Vec<&str> = doc.images.keys().map(String::as_str).collect();
    assert_eq!(names, ["kept.png", "logo.png"]);
}

#[test]
fn save_over_the_soft_cap_writes_and_warns() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    doc.table.insert(
        "author".to_string(),
        Value::String("a".repeat(49 * 1024 * 1024)),
    );
    doc.is_dirty = true;
    let mut state = EditorState::new(launcher.path().join("cache"));
    assert_eq!(save_and_report(&mut state, &mut doc, launcher.path()), None);
    let message = state.message.unwrap();
    assert!(message.contains("over 48 MB"), "{message}");
    assert!(launcher.path().join("skins").join("mine.cclskin").is_file());
    assert!(!doc.is_dirty);
}
