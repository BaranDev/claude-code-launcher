use crate::text;

use super::footer::slide_items;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TitleRoom {
    pub name: usize,
    pub notes: usize,
    pub is_sliding: bool,
}

pub(super) fn share_title_room(cells: usize, name_w: usize, notes_w: usize) -> TitleRoom {
    let left_for_name = cells.saturating_sub(notes_w);
    if notes_w == 0 || left_for_name >= name_w.min(24) {
        return TitleRoom {
            name: left_for_name,
            notes: notes_w,
            is_sliding: false,
        };
    }
    let notes = cells.saturating_sub(name_w).max(cells / 3).min(notes_w);
    TitleRoom {
        name: cells - notes,
        notes,
        is_sliding: notes < notes_w,
    }
}

pub(super) fn slide_notes(notes: &str, cells: usize, step: usize) -> String {
    let letters: Vec<char> = notes.trim_start().chars().collect();
    let gap = cells.min(2);
    let window: String = slide_items(&letters, ' ', step).take(cells - gap).collect();
    format!(
        "{}{}",
        " ".repeat(gap),
        text::take_cells(&window, cells - gap)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTICE: &str = "  \u{b7} Gets auto-deleted in 5 days";

    #[test]
    fn a_wide_row_shows_the_name_and_the_whole_notice() {
        let room = share_title_room(60, 19, text::width(NOTICE));
        assert!(!room.is_sliding);
        assert_eq!(room.notes, text::width(NOTICE));
        assert!(room.name >= 19);
    }

    #[test]
    fn a_narrow_row_keeps_the_name_and_slides_the_notice() {
        let room = share_title_room(33, 19, text::width(NOTICE));
        assert_eq!(
            room,
            TitleRoom {
                name: 19,
                notes: 14,
                is_sliding: true
            }
        );
    }

    #[test]
    fn a_long_name_leaves_a_third_for_the_notice() {
        let room = share_title_room(33, 80, text::width(NOTICE));
        assert_eq!((room.name, room.notes), (22, 11));
        assert!(room.is_sliding);
    }

    #[test]
    fn a_row_without_a_notice_never_slides() {
        for cells in 0..40 {
            let room = share_title_room(cells, 80, 0);
            assert_eq!((room.name, room.is_sliding), (cells, false));
        }
    }

    #[test]
    fn the_shares_always_fit_the_row() {
        for cells in 0..90 {
            for name_w in 0..90 {
                let room = share_title_room(cells, name_w, 31);
                assert!(room.is_sliding || room.name + room.notes <= cells.max(31));
                assert!(!room.is_sliding || room.name + room.notes == cells);
                assert_eq!(room.is_sliding, room.notes < 31);
            }
        }
    }

    #[test]
    fn a_sliding_notice_keeps_a_gap_after_the_name_and_shows_every_letter() {
        assert_eq!(slide_notes(NOTICE, 14, 0), "  \u{b7} Gets auto-");
        assert_eq!(slide_notes(NOTICE, 14, 7), "  auto-deleted");
        assert_eq!(slide_notes(NOTICE, 14, 17), "  ed in 5 days");
        assert_eq!(slide_notes(NOTICE, 1, 3), " ");
        assert_eq!(slide_notes(NOTICE, 0, 3), "");
    }

    #[test]
    fn wide_letters_never_grow_past_the_room() {
        for step in 0..30 {
            assert!(
                text::width(&slide_notes(
                    "  \u{b7} \u{65e5}\u{672c}\u{8a9e} work",
                    9,
                    step
                )) <= 9
            );
        }
    }
}
