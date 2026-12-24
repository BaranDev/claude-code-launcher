use super::look::{ChatLook, build_backdrop, build_chat_look};
use super::render::{Frame, paint_frame, resolve_color, write_frame_diff, write_plain_line};
use super::screen::{CellColor, CellText, ChatScreen};
use crate::color::Rgb;
use crate::skin::builtin_skin;

fn test_look() -> ChatLook {
    build_chat_look(&builtin_skin())
}

fn paint(screen: &ChatScreen, look: &ChatLook) -> Frame {
    let (cols, rows) = screen.size();
    paint_frame(screen, look, &build_backdrop(look, cols, rows))
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap()
}

#[test]
fn default_background_takes_backdrop() {
    let look = test_look();
    let screen = ChatScreen::new(4, 2);
    let backdrop: Vec<Rgb> = (0..8).map(|i| Rgb(i, i, i)).collect();
    let frame = paint_frame(&screen, &look, &backdrop);
    for (index, cell) in frame.cells.iter().enumerate() {
        assert_eq!(cell.bg, backdrop[index]);
        assert_eq!(cell.fg, look.foreground);
    }
}

#[test]
fn explicit_background_is_kept() {
    let look = test_look();
    let mut screen = ChatScreen::new(4, 2);
    screen.feed(b"\x1b[48;2;9;9;9m x");
    let frame = paint(&screen, &look);
    assert_eq!(frame.cells[1].text, CellText::One('x'));
    assert_eq!(frame.cells[1].bg, Rgb(9, 9, 9));
}

#[test]
fn a_sent_message_takes_the_skin_colors_in_every_claude_theme() {
    let look = test_look();
    let highlight = look.message_background.unwrap();
    let paint_cell = |colors: &str| {
        let mut screen = ChatScreen::new(4, 1);
        screen.feed(format!("\x1b[{colors}mx").as_bytes());
        let cell = paint(&screen, &look).cells[0].clone();
        (cell.fg, cell.bg)
    };
    for colors in [
        "38;2;255;255;255;48;2;50;50;50",
        "38;2;0;0;0;48;2;240;240;240",
        "38;2;168;168;168;48;2;55;55;55",
    ] {
        assert_eq!(paint_cell(colors), (look.foreground, highlight), "{colors}");
    }
    assert_eq!(
        paint_cell("38;2;215;119;87;48;2;50;50;50"),
        (Rgb(215, 119, 87), highlight)
    );
    assert_eq!(paint_cell("48;2;0;0;0").1, Rgb(0, 0, 0));
    assert_eq!(paint_cell("48;2;255;255;255").1, Rgb(255, 255, 255));
    assert_eq!(paint_cell("48;2;30;90;40").1, Rgb(30, 90, 40));
}

#[test]
fn indexed_colors_resolve() {
    let look = test_look();
    let fallback = Rgb(0, 0, 0);
    assert_eq!(
        resolve_color(CellColor::Indexed(1), &look, fallback),
        look.palette[1]
    );
    assert_eq!(
        resolve_color(CellColor::Indexed(196), &look, fallback),
        Rgb(255, 0, 0)
    );
    assert_eq!(
        resolve_color(CellColor::Indexed(244), &look, fallback),
        Rgb(128, 128, 128)
    );
    assert_eq!(
        resolve_color(CellColor::Default, &look, Rgb(1, 2, 3)),
        Rgb(1, 2, 3)
    );
}

#[test]
fn inverse_swaps_after_resolving() {
    let look = test_look();
    let mut screen = ChatScreen::new(4, 2);
    screen.feed(b"\x1b[38;2;1;2;3;48;2;4;5;6;7mA");
    let cell = &paint(&screen, &look).cells[0];
    assert_eq!(cell.fg, Rgb(4, 5, 6));
    assert_eq!(cell.bg, Rgb(1, 2, 3));
}

#[test]
fn identical_frames_write_no_cells() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 2);
    screen.feed(b"hello");
    let frame = paint(&screen, &look);
    let out = text_of(write_frame_diff(Some(&frame), &frame, None));
    assert_eq!(out, "\x1b[?2026h\x1b[?25l\x1b[?2026l");
}

#[test]
fn one_changed_cell_writes_only_that_cell() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 2);
    screen.feed(b"abc");
    let before = paint(&screen, &look);
    screen.feed(b"\x1b[1;2HX");
    let after = paint(&screen, &look);
    let out = text_of(write_frame_diff(Some(&before), &after, Some((2, 0))));
    assert_eq!(out.matches('X').count(), 1);
    assert!(!out.contains('a'));
    assert!(!out.contains('c'));
    assert!(out.contains("\x1b[1;2H"));
    assert!(out.contains("\x1b[1;3H\x1b[?25h"));
}

#[test]
fn wide_char_row_skips_spacer() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 1);
    screen.feed("漢x".as_bytes());
    let out = text_of(write_frame_diff(None, &paint(&screen, &look), None));
    assert!(out.contains("漢x"));
}

#[test]
fn size_change_writes_every_cell() {
    let look = test_look();
    let small = paint(&ChatScreen::new(2, 1), &look);
    let big = paint(&ChatScreen::new(3, 1), &look);
    let out = text_of(write_frame_diff(Some(&small), &big, None));
    assert_eq!(out.matches(' ').count(), 3);
}

#[test]
fn linked_cell_is_wrapped_in_osc8() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 1);
    screen.feed(b"\x1b]8;;https://a.b\x1b\\L\x1b]8;;\x1b\\");
    let out = text_of(write_frame_diff(None, &paint(&screen, &look), None));
    assert!(out.contains("\x1b]8;;https://a.b\x1b\\L\x1b]8;;\x1b\\"));
}

#[test]
fn plain_line_uses_default_background() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 1);
    screen.feed(b"hi");
    let line: Vec<_> = (0..6).map(|col| screen.cell(col, 0)).collect();
    let out = text_of(write_plain_line(&line, &look));
    assert!(out.contains("\x1b[49m"));
    assert!(!out.contains("48;2;"));
    assert!(out.contains("hi"));
    assert!(out.starts_with("\x1b[2K"));
    assert!(out.ends_with("\x1b[0m"));
}

fn plain_cells(screen: &ChatScreen) -> Vec<super::screen::ScreenCell> {
    let (cols, _) = screen.size();
    (0..cols).map(|col| screen.cell(col, 0)).collect()
}

#[test]
fn plain_line_keeps_explicit_background() {
    let look = test_look();
    let mut screen = ChatScreen::new(4, 1);
    screen.feed(b"\x1b[42mg");
    let out = text_of(write_plain_line(&plain_cells(&screen), &look));
    let Rgb(r, g, b) = look.palette[2];
    assert!(out.contains(&format!("48;2;{r};{g};{b}m")));
}

#[test]
fn plain_line_keeps_inverse_readable() {
    let look = test_look();
    let mut screen = ChatScreen::new(4, 1);
    screen.feed(b"\x1b[38;2;1;2;3;48;2;4;5;6;7mi");
    let out = text_of(write_plain_line(&plain_cells(&screen), &look));
    assert!(out.contains("38;2;4;5;6;48;2;1;2;3m"));
}

#[test]
fn full_width_plain_line_keeps_last_column() {
    let look = test_look();
    let mut source = ChatScreen::new(5, 1);
    source.feed(b"abcde");
    let mut model = ChatScreen::new(5, 2);
    model.feed(b"\x1b[1;1H");
    model.feed(&write_plain_line(&plain_cells(&source), &look));
    assert_eq!(model.cell(4, 0).text, CellText::One('e'));
}

#[test]
fn multi_codepoint_cell_is_followed_by_cup() {
    let look = test_look();
    let mut screen = ChatScreen::new(6, 1);
    screen.feed("e\u{301}x".as_bytes());
    let out = text_of(write_frame_diff(None, &paint(&screen, &look), None));
    assert!(out.contains("e\u{301}\x1b[1;2H"));
}

#[test]
fn hidden_cells_render_as_blanks() {
    let look = test_look();
    let mut screen = ChatScreen::new(10, 2);
    screen.feed(b"\x1b[8msecret\x1b[28m ok");
    let frame = paint(&screen, &look);
    assert_eq!(frame.cells[0].text, CellText::One(' '));
    assert_eq!(frame.cells[5].text, CellText::One(' '));
    assert_eq!(frame.cells[7].text, CellText::One('o'));
    let cells: Vec<_> = (0..10).map(|col| screen.cell(col, 0)).collect();
    let plain = text_of(write_plain_line(&cells, &look));
    assert!(!plain.contains("secret"));
}
