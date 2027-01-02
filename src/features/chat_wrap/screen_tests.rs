use super::screen::{CellColor, CellText, ChatScreen};
use crate::color::Rgb;

fn row_text(row: &[super::screen::ScreenCell]) -> String {
    row.iter().fold(String::new(), |mut text, cell| {
        cell.text.push_onto(&mut text);
        text
    })
}

#[test]
fn fed_text_lands_in_cells() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"hi");
    let h = screen.cell(0, 0);
    let i = screen.cell(1, 0);
    assert_eq!(h.text, CellText::One('h'));
    assert_eq!(i.text, CellText::One('i'));
    assert_eq!(h.fg, CellColor::Default);
    assert_eq!(h.bg, CellColor::Default);
    assert_eq!(i.fg, CellColor::Default);
    assert_eq!(i.bg, CellColor::Default);
}

#[test]
fn sgr_colors_map_to_cell_colors() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b[31mA\x1b[38;2;1;2;3mB");
    assert_eq!(screen.cell(0, 0).fg, CellColor::Indexed(1));
    assert_eq!(screen.cell(1, 0).fg, CellColor::Rgb(Rgb(1, 2, 3)));
}

#[test]
fn lines_leaving_the_top_are_returned_once() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"l0\r\nl1\r\nl2\r\nl3\r\nl4");
    let lines = screen.take_scrolled_out();
    assert_eq!(lines.len(), 2);
    assert!(row_text(&lines[0]).starts_with("l0"));
    assert!(row_text(&lines[1]).starts_with("l1"));
    assert!(screen.take_scrolled_out().is_empty());
}

#[test]
fn alt_screen_is_reported_and_keeps_no_history() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b[?1049h");
    screen.feed(b"a\r\nb\r\nc\r\nd\r\ne");
    assert!(screen.is_alt_screen());
    assert!(screen.take_scrolled_out().is_empty());
}

#[test]
fn cursor_report_uses_emulator_cursor() {
    let mut screen = ChatScreen::new(10, 5);
    screen.feed(b"\x1b[3;5H\x1b[6n");
    assert_eq!(screen.take_replies(), b"\x1b[3;5R");
    assert!(screen.take_replies().is_empty());
}

#[test]
fn osc8_link_is_stored_per_cell() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b]8;;https://a.b\x1b\\x\x1b]8;;\x1b\\y");
    assert_eq!(screen.cell(0, 0).link.as_deref(), Some("https://a.b"));
    assert_eq!(screen.cell(1, 0).link, None);
}

#[test]
fn wide_char_marks_spacer() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed("漢".as_bytes());
    assert!(screen.cell(0, 0).is_wide);
    assert!(screen.cell(1, 0).is_wide_spacer);
}

#[test]
fn resize_does_not_report_lines_as_scrolled_out() {
    let mut screen = ChatScreen::new(10, 5);
    screen.feed(b"a\r\nb\r\nc\r\nd\r\ne");
    screen.take_scrolled_out();
    screen.resize(10, 2);
    assert!(screen.take_scrolled_out().is_empty());

    let mut wide = ChatScreen::new(10, 5);
    wide.feed(b"aaaaaaaaaa\r\nbbbbbbbbbb\r\ncccccccccc");
    wide.take_scrolled_out();
    wide.resize(6, 5);
    assert!(wide.take_scrolled_out().is_empty());
}

#[test]
fn zero_size_is_clamped() {
    let mut screen = ChatScreen::new(0, 0);
    assert_eq!(screen.size(), (2, 1));
    screen.resize(0, 0);
    assert_eq!(screen.size(), (2, 1));
}

#[test]
fn text_area_size_query_is_answered() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b[18t");
    assert_eq!(screen.take_replies(), b"\x1b[8;3;10t");
}

#[test]
fn pixel_size_query_is_answered() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b[14t");
    assert_eq!(screen.take_replies(), b"\x1b[4;48;80t");
}

#[test]
fn background_color_query_uses_set_colors() {
    let mut screen = ChatScreen::new(10, 3);
    screen.set_query_colors(Rgb(1, 2, 3), Rgb(4, 5, 6), [Rgb(9, 9, 9); 16]);
    screen.feed(b"\x1b]11;?\x07");
    let reply = String::from_utf8(screen.take_replies()).unwrap();
    assert!(reply.contains("rgb:0404/0505/0606"), "{reply}");
}

#[test]
fn color_query_defaults_and_cube_follow_xterm() {
    let mut screen = ChatScreen::new(10, 3);
    screen.feed(b"\x1b]10;?\x07\x1b]4;196;?\x07\x1b]4;232;?\x07");
    let reply = String::from_utf8(screen.take_replies()).unwrap();
    assert!(reply.contains("rgb:e5e5/e5e5/e5e5"), "{reply}");
    assert!(reply.contains("rgb:ffff/0000/0000"), "{reply}");
    assert!(reply.contains("rgb:0808/0808/0808"), "{reply}");
}

#[test]
fn resize_on_alt_screen_does_not_leak_into_history() {
    let mut screen = ChatScreen::new(10, 5);
    screen.feed(b"a\r\nb\r\nc\r\nd\r\ne");
    screen.take_scrolled_out();
    screen.feed(b"\x1b[?1049h");
    screen.resize(10, 2);
    screen.feed(b"\x1b[?1049l");
    assert!(screen.take_scrolled_out().is_empty());
}

#[test]
fn a_wide_letter_fits_on_the_narrowest_screen() {
    let mut screen = ChatScreen::new(1, 3);
    screen.feed("\u{6f22}\u{1f600}".as_bytes());
    assert!(screen.cell(0, 0).is_wide);
}
