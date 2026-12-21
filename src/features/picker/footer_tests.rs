use std::time::{Duration, Instant};

use super::Picker;
use super::footer::{build_footer_line, count_slide_steps, is_footer_sliding, slide_cells};
use super::tests::{truecolor, visible_text};
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};

fn cells_of(text: &str) -> Vec<(String, char)> {
    text.chars().map(|letter| (String::new(), letter)).collect()
}

fn text_of(cells: &[(String, char)]) -> String {
    cells.iter().map(|(_, letter)| *letter).collect()
}

fn footer_text(picker: &Picker, painter: &Painter, width: usize) -> String {
    let skin = builtin_skin();
    let line = build_footer_line(picker, true, &skin.colors, painter, width);
    visible_text(&line.finish())
}

#[test]
fn footer_starts_with_the_logo_credit_and_keeps_every_hint_when_wide() {
    let text = footer_text(&Picker::new(), &truecolor(), 300);
    assert!(
        text.starts_with(" \u{2897}\u{28f6}\u{287a}barandev   "),
        "{text:?}"
    );
    assert!(text.contains("ctrl+n new chat"));
    assert!(text.contains("ctrl+k actions"));
}

#[test]
fn ascii_footer_drops_the_logo() {
    let text = footer_text(
        &Picker::new(),
        &Painter::new(ColorMode::TrueColor, false),
        300,
    );
    assert!(text.starts_with(" barandev   "), "{text:?}");
}

#[test]
fn footer_slides_right_to_left_and_wraps_with_a_gap() {
    let cells = cells_of("abcdef");
    assert_eq!(text_of(&slide_cells(cells.clone(), 10, 3)), "abcdef");
    assert_eq!(text_of(&slide_cells(cells.clone(), 4, 0)), "abcd");
    assert_eq!(text_of(&slide_cells(cells.clone(), 4, 2)), "cdef");
    assert_eq!(text_of(&slide_cells(cells.clone(), 4, 4)), "ef  ");
    assert_eq!(text_of(&slide_cells(cells.clone(), 4, 10)), "  ab");
    assert_eq!(text_of(&slide_cells(cells, 4, 12)), "abcd");
}

#[test]
fn footer_holds_still_before_sliding() {
    assert_eq!(count_slide_steps(Duration::from_millis(1400)), 0);
    assert_eq!(count_slide_steps(Duration::from_millis(1500 + 450)), 3);
}

#[test]
fn only_an_overflowing_footer_slides() {
    let skin = builtin_skin();
    let painter = truecolor();
    let picker = Picker::new();
    assert!(is_footer_sliding(&picker, true, &skin.colors, &painter, 40));
    assert!(!is_footer_sliding(
        &picker,
        true,
        &skin.colors,
        &painter,
        300
    ));
    let narrow = footer_text(&picker, &painter, 40);
    assert!(narrow.contains("barandev"), "{narrow:?}");
}

#[test]
fn the_credit_stays_still_while_the_hints_slide() {
    let mut picker = Picker::new();
    let still = footer_text(&picker, &truecolor(), 60);
    picker.opened_at = Instant::now()
        .checked_sub(Duration::from_millis(1500 + 150 * 5 + 75))
        .unwrap();
    let moved = footer_text(&picker, &truecolor(), 60);
    let credit = " \u{2897}\u{28f6}\u{287a}barandev   ";
    let hints_of = |text: &str| text.strip_prefix(credit).unwrap().to_string();
    assert_ne!(hints_of(&still), hints_of(&moved));
    let shared: String = hints_of(&still).chars().skip(5).collect();
    assert!(hints_of(&moved).starts_with(shared.trim_end()), "{moved:?}");
}

#[test]
fn a_footer_narrower_than_the_credit_still_shows_it() {
    let text = footer_text(&Picker::new(), &truecolor(), 12);
    assert!(text.contains("barandev"), "{text:?}");
}
