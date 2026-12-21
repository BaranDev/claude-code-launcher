use super::parse::parse_input;
use crate::skin::{FieldKind, MAX_LIST_ITEMS};

#[test]
fn peaks_beyond_the_cap_are_refused() {
    let pairs = |count: usize| vec!["0.5 0.5"; count].join(", ");
    assert!(parse_input(&FieldKind::Peaks, &pairs(MAX_LIST_ITEMS)).is_ok());
    assert!(parse_input(&FieldKind::Peaks, &pairs(MAX_LIST_ITEMS + 1)).is_err());
}

#[test]
fn glyph_lists_beyond_the_cap_are_refused() {
    let glyphs = |count: usize| vec!["a"; count].join(", ");
    assert!(parse_input(&FieldKind::GlyphList, &glyphs(MAX_LIST_ITEMS)).is_ok());
    assert!(parse_input(&FieldKind::GlyphList, &glyphs(MAX_LIST_ITEMS + 1)).is_err());
}

#[test]
fn color_lists_beyond_the_cap_are_refused() {
    let kind = FieldKind::ColorList {
        min: 1,
        max: MAX_LIST_ITEMS,
    };
    let colors = |count: usize| vec!["#112233"; count].join(",");
    assert!(parse_input(&kind, &colors(MAX_LIST_ITEMS)).is_ok());
    assert!(parse_input(&kind, &colors(MAX_LIST_ITEMS + 1)).is_err());
}
