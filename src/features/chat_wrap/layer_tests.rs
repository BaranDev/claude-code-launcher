use super::layer::SkinLayer;
use super::look::{ChatLook, build_chat_look};
use crate::color::Rgb;
use crate::skin::builtin_skin;

fn flat_look(base: Rgb) -> ChatLook {
    let mut skin = builtin_skin();
    skin.terminal.background = None;
    let mut look = build_chat_look(&skin);
    look.base = base;
    look
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

#[test]
fn default_background_cells_take_the_backdrop() {
    let mut layer = SkinLayer::new(flat_look(Rgb(26, 21, 40)), 8, 2);
    let out = text_of(layer.paint(b"\x1b[1;1Hhi", (8, 2)));
    assert!(out.contains("48;2;26;21;40"));
    assert!(out.contains("hi"));
}

#[test]
fn a_gray_background_of_the_launcher_itself_is_kept() {
    let mut layer = SkinLayer::new(flat_look(Rgb(26, 21, 40)), 8, 2);
    let out = text_of(layer.paint(b"\x1b[1;1H\x1b[48;2;50;50;50mX", (8, 2)));
    assert!(out.contains("48;2;50;50;50"));
}

#[test]
fn explicit_background_is_kept() {
    let mut layer = SkinLayer::new(flat_look(Rgb(26, 21, 40)), 8, 2);
    let out = text_of(layer.paint(b"\x1b[1;1H\x1b[48;2;200;10;10mX", (8, 2)));
    assert!(out.contains("48;2;200;10;10"));
}

#[test]
fn padding_color_is_sent_on_first_paint_and_after_resize_only() {
    let mut layer = SkinLayer::new(flat_look(Rgb(26, 21, 40)), 8, 2);
    let first = text_of(layer.paint(b"a", (8, 2)));
    assert!(first.contains("\x1b]11;rgb:1a/15/28\x1b\\"));
    let second = text_of(layer.paint(b"b", (8, 2)));
    assert!(!second.contains("\x1b]11;"));
    let resized = text_of(layer.paint(b"c", (10, 3)));
    assert!(resized.contains("\x1b]11;"));
}

#[test]
fn cursor_stays_hidden_unless_shown() {
    let mut layer = SkinLayer::new(flat_look(Rgb(0, 0, 0)), 8, 2);
    let hidden = text_of(layer.paint(b"a", (8, 2)));
    assert!(!hidden.contains("\x1b[?25h"));
    let shown = text_of(layer.paint(b"\x1b[?25h", (8, 2)));
    assert!(shown.contains("\x1b[?25h"));
}

#[test]
fn new_look_repaints_everything_with_new_colors() {
    let mut layer = SkinLayer::new(flat_look(Rgb(1, 2, 3)), 4, 1);
    let _ = layer.paint(b"", (4, 1));
    layer.set_look(flat_look(Rgb(9, 9, 9)));
    let out = text_of(layer.paint(b"", (4, 1)));
    assert!(out.contains("48;2;9;9;9"));
    assert!(out.contains("\x1b]11;rgb:09/09/09"));
}

#[test]
fn a_changed_row_is_rewritten_whole() {
    let mut layer = SkinLayer::new(flat_look(Rgb(0, 0, 0)), 12, 2);
    let _ = layer.paint(b"\x1b[1;1Hhello world\x1b[2;1Hsecond", (12, 2));
    let out = text_of(layer.paint(b"\x1b[1;1Hj", (12, 2)));
    assert!(out.contains("jello world"), "{out:?}");
    assert!(!out.contains("second"), "{out:?}");
}
