use super::look::{ChatLook, build_backdrop, build_chat_look, find_edge_color};
use crate::color::{Rgb, mix};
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
    let grid = build_backdrop(&look, 4, 2);
    assert_eq!(grid.len(), 8);
    assert!(grid[0].0 > grid[3].0);
    assert!(grid[4].0 > grid[7].0);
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
fn edge_color_averages_only_the_border_cells() {
    let mut grid = vec![Rgb(40, 80, 120); 9];
    grid[4] = Rgb(255, 255, 255);
    assert_eq!(find_edge_color(&grid, 3, 3), Rgb(40, 80, 120));
}

#[test]
fn edge_color_of_an_empty_grid_is_black() {
    assert_eq!(find_edge_color(&[], 0, 0), Rgb(0, 0, 0));
}
