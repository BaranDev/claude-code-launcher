use std::time::Instant;

use super::look::{ChatLook, EDGE_REPEAT, build_backdrop, build_edge_sequence, is_due};
use super::render::{Frame, paint_frame, write_frame_diff};
use super::screen::{CellText, ChatScreen};
use crate::color::{Rgb, average_edges};

pub struct SkinLayer {
    look: ChatLook,
    screen: ChatScreen,
    backdrop: Vec<Rgb>,
    previous: Option<Frame>,
    edge_at: Instant,
}

fn keep_every_background(look: ChatLook) -> ChatLook {
    ChatLook {
        message_background: None,
        ..look
    }
}

impl SkinLayer {
    pub fn new(look: ChatLook, cols: u16, rows: u16) -> SkinLayer {
        let look = keep_every_background(look);
        let mut screen = ChatScreen::new(cols, rows);
        screen.feed(b"\x1b[?25l");
        let (cols, rows) = screen.size();
        let backdrop = build_backdrop(&look, cols, rows);
        SkinLayer {
            look,
            screen,
            backdrop,
            previous: None,
            edge_at: Instant::now(),
        }
    }

    pub fn set_look(&mut self, look: ChatLook) {
        self.look = keep_every_background(look);
        self.rebuild_backdrop();
    }

    pub fn paint(&mut self, bytes: &[u8], size: (u16, u16)) -> Vec<u8> {
        self.follow_size(size);
        self.screen.feed(bytes);
        let _ = self.screen.take_scrolled_out();
        let _ = self.screen.take_replies();
        let mut out = self.take_due_edge_color().into_bytes();
        let frame = paint_frame(&self.screen, &self.look, &self.backdrop);
        let cursor = self
            .screen
            .is_cursor_visible()
            .then(|| self.screen.cursor());
        let baseline = forget_changed_rows(self.previous.take(), &frame);
        out.extend(write_frame_diff(baseline.as_ref(), &frame, cursor));
        self.previous = Some(frame);
        out
    }

    pub fn read_edge_color(&self) -> Rgb {
        let (cols, _) = self.screen.size();
        average_edges(&self.backdrop, usize::from(cols))
    }

    pub fn take_due_edge_color(&mut self) -> String {
        if !is_due(&mut self.edge_at, EDGE_REPEAT) {
            return String::new();
        }
        build_edge_sequence(self.read_edge_color())
    }

    fn follow_size(&mut self, (cols, rows): (u16, u16)) {
        let wanted = (cols.max(1), rows.max(1));
        if wanted == self.screen.size() {
            return;
        }
        self.screen.resize(cols, rows);
        self.rebuild_backdrop();
    }

    fn rebuild_backdrop(&mut self) {
        let (cols, rows) = self.screen.size();
        self.backdrop = build_backdrop(&self.look, cols, rows);
        self.previous = None;
        self.edge_at = Instant::now();
    }
}

fn forget_changed_rows(previous: Option<Frame>, next: &Frame) -> Option<Frame> {
    let mut baseline =
        previous.filter(|frame| frame.cols == next.cols && frame.rows == next.rows)?;
    let cols = usize::from(next.cols).max(1);
    baseline
        .cells
        .chunks_mut(cols)
        .zip(next.cells.chunks(cols))
        .filter(|(old_row, new_row)| old_row != new_row)
        .for_each(|(old_row, _)| {
            old_row
                .iter_mut()
                .for_each(|cell| cell.text = CellText::One('\0'))
        });
    Some(baseline)
}

#[cfg(test)]
mod edge_tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::features::chat_wrap::look::build_chat_look;
    use crate::skin::builtin_skin;

    #[test]
    fn the_edge_color_is_sent_again_after_a_while_and_after_a_resize() {
        let mut layer = SkinLayer::new(build_chat_look(&builtin_skin()), 20, 5);
        let has_edge = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).contains("\x1b]11;rgb:");
        assert!(has_edge(layer.paint(b"a", (20, 5))));
        assert!(!has_edge(layer.paint(b"b", (20, 5))));
        assert!(has_edge(layer.paint(b"c", (30, 5))));
        assert!(layer.take_due_edge_color().is_empty());
        layer.edge_at = Instant::now() - Duration::from_millis(1);
        assert!(layer.take_due_edge_color().starts_with("\x1b]11;rgb:"));
        assert!(layer.take_due_edge_color().is_empty());
    }
}
