use super::look::{ChatLook, build_backdrop, build_chat_look};
use crate::color::{Rgb, average_edges, mix};
use crate::setup::profile::derive_scheme;
use crate::skin::test_png::{encode_rgba, encode_solid};
use crate::skin::{Skin, builtin_skin};

fn skin_with_picture(bytes: Vec<u8>, opacity: f32) -> Skin {
    let mut skin = builtin_skin();
    skin.terminal.background = Some("bg.png".to_string());
    skin.terminal.background_opacity = opacity;
    skin.images.insert("bg.png".to_string(), bytes);
    skin
}

fn split_picture() -> Vec<u8> {
    let data: Vec<u8> = (0..4)
        .flat_map(|_| {
            (0..16).flat_map(|x| match x < 8 {
                true => [255, 255, 255, 255],
                false => [0, 0, 0, 255],
            })
        })
        .collect();
    encode_rgba(16, 4, &data)
}

fn black_look(picture_bytes: Vec<u8>, opacity: f32) -> ChatLook {
    let mut look = build_chat_look(&skin_with_picture(picture_bytes, opacity));
    look.base = Rgb(0, 0, 0);
    look
}

#[test]
fn backdrop_without_picture_is_flat_base() {
    let mut skin = builtin_skin();
    skin.terminal.background = None;
    let look = build_chat_look(&skin);
    assert!(look.picture.is_none());
    let grid = build_backdrop(&look, 6, 3);
    assert_eq!(grid.len(), 18);
    assert!(grid.iter().all(|cell| *cell == look.base));
}

#[test]
fn backdrop_blends_picture_over_base_at_skin_opacity() {
    let look = black_look(encode_solid(4, 4, [255, 0, 0, 255]), 0.25);
    let expected = mix(Rgb(0, 0, 0), Rgb(255, 0, 0), 0.25);
    let grid = build_backdrop(&look, 3, 2);
    assert!(grid.iter().all(|cell| *cell == expected));
}

#[test]
fn backdrop_cover_crops_wide_picture() {
    let look = black_look(split_picture(), 1.0);
    let grid = build_backdrop(&look, 40, 20);
    assert_eq!(grid.len(), 800);
    let middle = 10 * 40;
    assert_eq!(grid[middle + 10], Rgb(255, 255, 255));
    assert_eq!(grid[middle + 30], Rgb(0, 0, 0));
}

#[test]
fn broken_picture_gives_flat_base_not_a_fallback() {
    let look = build_chat_look(&skin_with_picture(b"not a png".to_vec(), 1.0));
    assert!(look.picture.is_none());
    let grid = build_backdrop(&look, 2, 2);
    assert!(grid.iter().all(|cell| *cell == look.base));
}

#[test]
fn palette_follows_skin_scheme() {
    let skin = builtin_skin();
    let scheme = skin
        .terminal
        .scheme
        .clone()
        .unwrap_or_else(|| derive_scheme(&skin.colors));
    let look = build_chat_look(&skin);
    assert_eq!(look.palette[1], scheme.red);
    assert_eq!(look.palette[9], scheme.bright_red);
    assert_eq!(look.foreground, scheme.foreground);
    assert_eq!(look.base, scheme.background);
}

#[test]
fn the_picture_melts_into_one_color_at_every_edge() {
    let look = black_look(split_picture(), 1.0);
    for (cols, rows) in [(1, 1), (2, 1), (4, 2), (20, 5), (80, 24), (209, 51)] {
        let grid = build_backdrop(&look, cols, rows);
        let edge = grid[0];
        let (wide, tall) = (usize::from(cols), usize::from(rows));
        assert_eq!(average_edges(&grid, wide), edge);
        for (index, color) in grid.iter().enumerate() {
            let (col, row) = (index % wide, index / wide);
            let is_edge = col == 0 || row == 0 || col + 1 == wide || row + 1 == tall;
            assert!(!is_edge || *color == edge, "{cols}x{rows} {col},{row}");
        }
    }
}

#[test]
fn an_empty_window_has_no_backdrop() {
    let look = black_look(split_picture(), 1.0);
    assert!(build_backdrop(&look, 0, 0).is_empty());
    assert!(build_backdrop(&look, 5, 0).is_empty());
}
