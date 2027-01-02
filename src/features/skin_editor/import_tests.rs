use std::fs;
use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::doc::{EditorDoc, read_value};
use super::import::import_picture;
use super::import_input::complete_path;
use super::keys::handle_editor_key;
use super::rows::{Row, list_rows};
use super::start::{StartingPoint, open_doc};
use super::state::{EditorState, Pane};
use crate::skin::test_png::{encode_blank, encode_solid};

fn open_test_doc() -> EditorDoc {
    let launcher = tempfile::tempdir().unwrap();
    open_doc(
        StartingPoint::Builtin("synthwave".to_string()),
        "mine",
        launcher.path(),
        "synthwave",
    )
    .unwrap()
}

fn write_picture(folder: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = folder.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(state: &mut EditorState, doc: &mut EditorDoc, text: &str) {
    for glyph in text.chars() {
        handle_editor_key(state, doc, key(KeyCode::Char(glyph)));
    }
}

#[test]
fn import_refuses_bad_pictures() {
    let folder = tempfile::tempdir().unwrap();
    let wide = write_picture(folder.path(), "wide.png", &encode_blank(2049, 10));
    let text = write_picture(folder.path(), "notes.png", b"not a picture");
    let missing = folder.path().join("missing.png");
    for file in [wide, text, missing] {
        let mut doc = open_test_doc();
        let before = doc.clone();
        let outcome = import_picture(&mut doc, "logo.file", &file, 1);
        let message = outcome.unwrap_err();
        assert!(message.contains(file.file_name().unwrap().to_str().unwrap()));
        assert_eq!(doc, before);
    }
}

#[test]
fn import_sets_the_field_and_marks_dirty() {
    let folder = tempfile::tempdir().unwrap();
    let file = write_picture(
        folder.path(),
        "face.png",
        &encode_solid(32, 32, [1, 2, 3, 255]),
    );
    let mut doc = open_test_doc();
    doc.is_dirty = false;
    let summary = import_picture(&mut doc, "logo.file", &file, 1).unwrap();
    assert_eq!(summary, "face.png, 32x32, 1 frame");
    assert_eq!(
        read_value(&doc, "logo.file").unwrap().as_str(),
        Some("face.png")
    );
    assert!(doc.images.contains_key("face.png"));
    assert!(doc.is_dirty);
    let sheet = write_picture(
        folder.path(),
        "sheet.png",
        &encode_solid(32, 8, [1, 2, 3, 255]),
    );
    let summary = import_picture(&mut doc, "layers.0.file", &sheet, 4).unwrap();
    assert_eq!(summary, "sheet.png, 8x8, 4 frames");
}

#[test]
fn import_dedupes_names() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let third = tempfile::tempdir().unwrap();
    let fourth = tempfile::tempdir().unwrap();
    let red = encode_solid(4, 4, [255, 0, 0, 255]);
    let blue = encode_solid(4, 4, [0, 0, 255, 255]);
    let green = encode_solid(4, 4, [0, 255, 0, 255]);
    let mut doc = open_test_doc();
    let one = write_picture(first.path(), "dot.png", &red);
    let same = write_picture(second.path(), "dot.png", &red);
    let other = write_picture(fourth.path(), "dot.png", &blue);
    let another = write_picture(third.path(), "dot.png", &green);
    import_picture(&mut doc, "logo.file", &one, 1).unwrap();
    import_picture(&mut doc, "logo.file", &same, 1).unwrap();
    assert_eq!(
        read_value(&doc, "logo.file").unwrap().as_str(),
        Some("dot.png")
    );
    import_picture(&mut doc, "logo.file", &other, 1).unwrap();
    assert_eq!(
        read_value(&doc, "logo.file").unwrap().as_str(),
        Some("dot-2.png")
    );
    import_picture(&mut doc, "logo.file", &another, 1).unwrap();
    assert_eq!(
        read_value(&doc, "logo.file").unwrap().as_str(),
        Some("dot-3.png")
    );
    assert_eq!(doc.images["dot.png"], red);
    assert_eq!(doc.images["dot-2.png"], blue);
    assert_eq!(doc.images["dot-3.png"], green);
}

#[test]
fn tab_completes_png_paths() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("artwork")).unwrap();
    fs::write(folder.path().join("sunset-a.png"), b"x").unwrap();
    fs::write(folder.path().join("sunset-b.png"), b"x").unwrap();
    fs::write(folder.path().join("sunset.txt"), b"x").unwrap();
    let home = folder.path();
    let base = format!("{}{}", home.display(), std::path::MAIN_SEPARATOR);
    assert_eq!(
        complete_path(&format!("{base}su"), home),
        Some(format!("{base}sunset-"))
    );
    assert_eq!(
        complete_path(&format!("{base}sunset-a"), home),
        Some(format!("{base}sunset-a.png"))
    );
    assert_eq!(
        complete_path(&format!("{base}art"), home),
        Some(format!("{base}artwork{}", std::path::MAIN_SEPARATOR))
    );
    assert_eq!(complete_path(&format!("{base}zzz"), home), None);
    assert_eq!(
        complete_path(&format!("\"{base}sunset-b"), home),
        Some(format!("{base}sunset-b.png"))
    );
}

#[test]
fn a_picture_gets_a_name_the_saved_skin_accepts() {
    let folder = tempfile::tempdir().unwrap();
    let bytes = encode_solid(4, 4, [255, 0, 0, 255]);
    let mut doc = open_test_doc();
    for (name, key) in [("dot", "dot.png"), ("a..b.PNG", "a-b.PNG")] {
        let file = write_picture(folder.path(), name, &bytes);
        import_picture(&mut doc, "logo.file", &file, 1).unwrap();
        assert_eq!(read_value(&doc, "logo.file").unwrap().as_str(), Some(key));
    }
}

#[test]
fn letters_typed_with_altgr_arrive() {
    let altgr = |letter| {
        KeyEvent::new(
            KeyCode::Char(letter),
            KeyModifiers::CONTROL | KeyModifiers::ALT,
        )
    };
    let mut doc = open_test_doc();
    let mut state = EditorState::new(tempfile::tempdir().unwrap().keep());
    state.input = Some(String::new());
    handle_editor_key(&mut state, &mut doc, altgr('#'));
    assert_eq!(state.input.as_deref(), Some("#"));
    state.input = None;
    state.import_path = Some("D:".to_string());
    handle_editor_key(&mut state, &mut doc, altgr('\\'));
    assert_eq!(state.import_path.as_deref(), Some("D:\\"));
}

#[test]
fn enter_type_enter_imports_into_the_logo_field() {
    let folder = tempfile::tempdir().unwrap();
    let file = write_picture(
        folder.path(),
        "mine.png",
        &encode_solid(8, 8, [9, 9, 9, 255]),
    );
    let mut doc = open_test_doc();
    let mut state = EditorState::new(tempfile::tempdir().unwrap().keep());
    state.pane = Pane::Fields;
    state.section = 2;
    state.field = list_rows(&state, &doc)
        .iter()
        .position(|row| matches!(row, Row::Field(field) if field.path == "logo.file"))
        .unwrap();
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert!(state.is_typing());
    let quoted = format!("\"{}\"", file.display());
    type_text(&mut state, &mut doc, &quoted);
    handle_editor_key(&mut state, &mut doc, key(KeyCode::Enter));
    assert!(!state.is_typing());
    assert_eq!(state.message.as_deref(), Some("mine.png, 8x8, 1 frame"));
    assert_eq!(
        read_value(&doc, "logo.file").unwrap().as_str(),
        Some("mine.png")
    );
    assert!(doc.images.contains_key("mine.png"));
}
