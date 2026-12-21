use super::compositor::Compositor;
use super::look::build_chat_look;
use super::screen::{CellColor, ChatScreen};
use crate::skin::builtin_skin;

struct Model {
    screen: ChatScreen,
    history: Vec<String>,
}

impl Model {
    fn new(cols: u16, rows: u16) -> Model {
        Model {
            screen: ChatScreen::new(cols, rows),
            history: Vec::new(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.screen.feed(bytes);
        for line in self.screen.take_scrolled_out() {
            self.history.push(line_text(&line));
        }
    }

    fn visible(&self) -> Vec<String> {
        let (cols, rows) = self.screen.size();
        (0..rows)
            .map(|row| {
                let cells: Vec<_> = (0..cols).map(|col| self.screen.cell(col, row)).collect();
                line_text(&cells)
            })
            .collect()
    }

    fn all_text(&self) -> Vec<String> {
        self.history
            .iter()
            .cloned()
            .chain(self.visible())
            .filter(|line| !line.is_empty())
            .collect()
    }
}

fn line_text(cells: &[super::screen::ScreenCell]) -> String {
    let text: String = cells.iter().map(|cell| cell.text.as_str()).collect();
    text.trim_end().to_string()
}

fn compositor(cols: u16, rows: u16) -> Compositor {
    Compositor::new(build_chat_look(&builtin_skin()), cols, rows)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn burst_larger_than_screen_lands_in_history_in_order() {
    let mut comp = compositor(20, 10);
    let mut model = Model::new(20, 10);
    model.feed(&comp.start());
    let text: Vec<String> = (0..25).map(|i| format!("line {i}")).collect();
    let output = comp.on_output(text.join("\r\n").as_bytes());
    model.feed(&output.to_terminal);
    model.feed(&comp.render());
    assert_eq!(model.all_text(), text);
}

#[test]
fn alt_screen_round_trip_mirrors_and_restores() {
    let mut comp = compositor(20, 10);
    let mut model = Model::new(20, 10);
    model.feed(&comp.start());
    let first = comp.on_output(b"before\r\n");
    let enter = comp.on_output(b"\x1b[?1049h fullscreen");
    assert!(contains(&enter.to_terminal, b"\x1b[?1049h"));
    model.feed(&first.to_terminal);
    model.feed(&enter.to_terminal);
    model.feed(&comp.render());
    let leave = comp.on_output(b"\x1b[?1049l");
    assert!(contains(&leave.to_terminal, b"\x1b[?1049l"));
    model.feed(&leave.to_terminal);
    model.feed(&comp.render());
    let visible = model.visible().join("\n");
    assert!(visible.contains("before"));
    assert!(!visible.contains("fullscreen"));
}

#[test]
fn finish_resets_every_mirrored_mode() {
    let mut comp = compositor(20, 10);
    comp.on_output(b"\x1b[?9001h\x1b[?1004h\x1b[?2004h\x1b[?1049h\x1b[?1000h\x1b[?1006h\x1b[>1u");
    let out = comp.finish();
    for needle in [
        "?9001l",
        "?1004l",
        "?2004l",
        "?1000l",
        "?1006l",
        "\x1b[<u",
        "?1049l",
        "\x1b[0m",
        "\x1b[?25h",
    ] {
        assert!(contains(&out, needle.as_bytes()), "missing {needle:?}");
    }
}

#[test]
fn mouse_modes_mirror_only_on_alt_screen() {
    let mut comp = compositor(20, 10);
    let main = comp.on_output(b"\x1b[?1000h");
    assert!(!contains(&main.to_terminal, b"?1000h"));
    let alt = comp.on_output(b"\x1b[?1049h");
    assert!(contains(&alt.to_terminal, b"?1000h"));
    let back = comp.on_output(b"\x1b[?1049l");
    assert!(contains(&back.to_terminal, b"?1000l"));
}

#[test]
fn resize_rebuilds_backdrop_and_repaints() {
    let mut comp = compositor(20, 10);
    comp.resize(30, 12);
    comp.on_output(b"x");
    let mut model = Model::new(30, 12);
    model.feed(&comp.render());
    assert!(matches!(model.screen.cell(29, 11).bg, CellColor::Rgb(_)));
}

#[test]
fn replies_go_to_child_not_terminal() {
    let mut comp = compositor(20, 10);
    let output = comp.on_output(b"\x1b[6n");
    assert!(contains(&output.to_child, b"R"));
    assert!(!contains(&output.to_terminal, b"R"));
}

#[test]
fn progress_and_title_pass_through() {
    let mut comp = compositor(20, 10);
    let output = comp.on_output(b"\x1b]9;4;3;0\x07\x1b]0;chat\x07");
    assert!(contains(&output.to_terminal, b"\x1b]9;4;3;0\x07"));
    assert!(contains(&output.to_terminal, b"\x1b]0;chat\x07"));
}
