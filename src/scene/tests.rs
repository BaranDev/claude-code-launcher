use super::*;
use crate::skin::{Anchor, ImageLayer, Rgba, Sprite, builtin_skin};

fn render_with(skin: &Skin, w: usize, rows: usize, frame: &Frame) -> Canvas {
    Scene::new(skin, w, rows).render(skin, &ImageSet::default(), frame)
}

fn render_default(w: usize, rows: usize, frame: &Frame) -> Canvas {
    render_with(&builtin_skin(), w, rows, frame)
}

fn skin_with_title(title: &str) -> Skin {
    let mut skin = builtin_skin();
    skin.text.title = title.to_string();
    skin
}

fn differing_columns(a: &Canvas, b: &Canvas) -> Vec<usize> {
    (0..a.w)
        .filter(|x| (0..a.h).any(|y| a.get(*x, y) != b.get(*x, y)))
        .collect()
}

#[test]
fn horizon_row_uses_horizon_color() {
    let canvas = render_default(34, 8, &Frame::at(2.0));
    let Rgb(r, g, b) = canvas.get(5, 9);
    assert_eq!(r, 255);
    assert!((120..=154).contains(&g), "green {g}");
    assert!((215..=225).contains(&b), "blue {b}");
}

#[test]
fn small_sun_has_no_stripes() {
    let canvas = render_default(34, 8, &Frame::at(2.0));
    for y in 2..=8 {
        let Rgb(r, _, _) = canvas.get(17, y);
        assert!(r >= 250, "row {y} is not sun colored: {r}");
    }
}

#[test]
fn big_sun_has_stripes() {
    let skin = builtin_skin();
    let canvas = render_with(&skin, 120, 30, &Frame::at(2.0));
    let sky = Scene::new(&skin, 120, 30);
    let Prepared::SkyRows(rows) = &sky.prepared[0] else {
        panic!("first layer is the sky");
    };
    let striped = (20..37).filter(|y| canvas.get(60, *y) == rows[*y]).count();
    assert!(striped >= 3, "only {striped} sky colored rows in the sun");
}

#[test]
fn title_is_centered_for_any_text() {
    assert_eq!(title_width("CLAUDE", 1), 6 * 7 - 2);
    let frame = Frame::at(2.0);
    let with_title = render_with(&skin_with_title("HI"), 34, 8, &frame);
    let without_title = render_with(&skin_with_title(""), 34, 8, &frame);
    let columns = differing_columns(&with_title, &without_title);
    let first = *columns.first().unwrap();
    let last = *columns.last().unwrap();
    let off_center = (first + last + 1) as isize - 34;
    assert!(off_center.abs() <= 1, "off by {off_center}");
}

#[test]
fn unknown_glyph_draws_blank() {
    assert_eq!(title_width("A~B", 1), 3 * 7 - 2);
    let frame = Frame::at(2.0);
    render_with(&skin_with_title("A~B"), 34, 8, &frame);
    let with_blank = render_with(&skin_with_title("A B"), 34, 8, &frame);
    let with_unknown = render_with(&skin_with_title("A~B"), 34, 8, &frame);
    assert!(differing_columns(&with_blank, &with_unknown).is_empty());
}

#[test]
fn lowercase_draws_like_uppercase() {
    let frame = Frame::at(2.0);
    let lower = render_with(&skin_with_title("claude"), 34, 8, &frame);
    let upper = render_with(&skin_with_title("CLAUDE"), 34, 8, &frame);
    assert!(differing_columns(&lower, &upper).is_empty());
}

#[test]
fn layers_follow_skin_order_and_absence() {
    let rim = Rgb(255, 90, 200);
    let full = builtin_skin();
    let mut without_mountains = builtin_skin();
    without_mountains
        .layers
        .retain(|layer| !matches!(layer, Layer::Mountains { .. }));
    let frame = Frame::at(2.0);
    let has_rim =
        |canvas: &Canvas| (0..canvas.h).any(|y| (0..canvas.w).any(|x| canvas.get(x, y) == rim));
    assert!(has_rim(&render_with(&full, 120, 30, &frame)));
    assert!(!has_rim(&render_with(&without_mountains, 120, 30, &frame)));
}

#[test]
fn fade_darkens_everything() {
    let bright = render_default(120, 30, &Frame::at(2.0));
    let faded = render_default(
        120,
        30,
        &Frame {
            fade: 1.0,
            ..Frame::at(2.0)
        },
    );
    for y in 0..bright.h {
        for x in 0..bright.w {
            let Rgb(r, g, b) = bright.get(x, y);
            let Rgb(fr, fg, fb) = faded.get(x, y);
            assert!(fr <= r && fg <= g && fb <= b);
            assert_eq!((fr, fg, fb), (0, 0, 0));
        }
    }
}

#[test]
fn renders_tiny_sizes() {
    for (w, rows) in [(1, 1), (2, 1), (10, 3), (34, 8)] {
        let skin = builtin_skin();
        let canvas =
            Scene::new(&skin, w, rows).render(&skin, &ImageSet::default(), &Frame::at(1.0));
        assert_eq!((canvas.w, canvas.h), (w, rows * 2));
    }
}

#[test]
fn renders_zero_rows_and_deep_camera_moves() {
    render_default(0, 0, &Frame::at(1.0));
    render_default(34, 0, &Frame::at(1.0));
    for cam in [0, 5, 40, 200] {
        let frame = Frame {
            cam,
            lift: 2.5,
            title_alpha: vec![0.0, 0.5, 1.0],
            ..Frame::at(3.0)
        };
        render_default(120, 30, &frame);
        render_default(10, 3, &frame);
    }
}

#[test]
fn horizon_setting_moves_the_floor() {
    let mut skin = builtin_skin();
    skin.scene.horizon = 1.0;
    render_with(&skin, 34, 8, &Frame::at(2.0));
    skin.scene.horizon = 0.0;
    render_with(&skin, 34, 8, &Frame::at(2.0));
}

#[test]
#[ignore]
fn timing_at_200x50() {
    let skin = builtin_skin();
    let scene = Scene::new(&skin, 200, 50);
    let images = ImageSet::default();
    let started = std::time::Instant::now();
    for i in 0..100 {
        scene.render(&skin, &images, &Frame::at(2.0 + i as f32 * 0.03));
    }
    println!("average render: {:?}", started.elapsed() / 100);
}

fn rgba_sprite(w: usize, h: usize, frames: Vec<Vec<Rgba>>) -> Sprite {
    Sprite { w, h, frames }
}

fn solid_sprite(w: usize, h: usize, pixel: Rgba) -> Sprite {
    rgba_sprite(w, h, vec![vec![pixel; w * h]])
}

const RED: Rgba = Rgba(255, 0, 0, 255);
const BLUE: Rgba = Rgba(0, 0, 255, 255);

fn as_rgb(pixel: Rgba) -> Rgb {
    Rgb(pixel.0, pixel.1, pixel.2)
}

fn image_skin(layers: Vec<Layer>) -> Skin {
    let mut skin = builtin_skin();
    skin.layers = layers;
    skin
}

fn image_layer() -> ImageLayer {
    ImageLayer::default()
}

fn render_images(skin: &Skin, images: &ImageSet, w: usize, rows: usize, frame: &Frame) -> Canvas {
    Scene::new(skin, w, rows).render(skin, images, frame)
}

fn one_layer(sprite: Sprite) -> ImageSet {
    ImageSet {
        layers: vec![Some(sprite)],
        ..ImageSet::default()
    }
}

#[test]
fn image_layer_draws_at_anchor_and_offset() {
    let layer = ImageLayer {
        anchor: Anchor::BottomRight,
        offset: [-1, 0],
        ..image_layer()
    };
    let skin = image_skin(vec![Layer::Image(layer)]);
    let images = one_layer(solid_sprite(2, 2, RED));
    let canvas = render_images(&skin, &images, 10, 4, &Frame::at(0.0));
    let background = skin.colors.background;
    assert_eq!(canvas.get(7, 6), as_rgb(RED));
    assert_eq!(canvas.get(8, 7), as_rgb(RED));
    assert_eq!(canvas.get(9, 7), background);
    assert_eq!(canvas.get(6, 6), background);
    assert_eq!(canvas.get(0, 0), background);
}

#[test]
fn every_anchor_lands_in_its_corner_or_edge() {
    let cases = [
        (Anchor::TopLeft, (0, 0)),
        (Anchor::Top, (4, 0)),
        (Anchor::TopRight, (8, 0)),
        (Anchor::Left, (0, 3)),
        (Anchor::Center, (4, 3)),
        (Anchor::Right, (8, 3)),
        (Anchor::BottomLeft, (0, 6)),
        (Anchor::Bottom, (4, 6)),
        (Anchor::BottomRight, (8, 6)),
    ];
    for (anchor, (x, y)) in cases {
        let skin = image_skin(vec![Layer::Image(ImageLayer {
            anchor,
            ..image_layer()
        })]);
        let images = one_layer(solid_sprite(2, 2, RED));
        let canvas = render_images(&skin, &images, 10, 4, &Frame::at(0.0));
        assert_eq!(canvas.get(x, y), as_rgb(RED), "{anchor:?}");
        assert_eq!(canvas.get(x + 1, y + 1), as_rgb(RED), "{anchor:?}");
    }
}

#[test]
fn transparent_pixels_show_layer_below() {
    let sky_only = image_skin(vec![Layer::Sky {
        colors: vec![Rgb(10, 20, 30), Rgb(200, 100, 50)],
    }]);
    let with_image = image_skin(vec![
        Layer::Sky {
            colors: vec![Rgb(10, 20, 30), Rgb(200, 100, 50)],
        },
        Layer::Image(image_layer()),
    ]);
    let images = ImageSet {
        layers: vec![None, Some(solid_sprite(4, 4, Rgba(255, 0, 0, 0)))],
        ..ImageSet::default()
    };
    let frame = Frame::at(1.0);
    let expected = render_images(&sky_only, &ImageSet::default(), 20, 6, &frame);
    let actual = render_images(&with_image, &images, 20, 6, &frame);
    for y in 0..actual.h {
        for x in 0..actual.w {
            assert_eq!(actual.get(x, y), expected.get(x, y), "{x},{y}");
        }
    }
}

#[test]
fn partial_alpha_blends_with_the_layer_below() {
    let skin = image_skin(vec![Layer::Image(image_layer())]);
    let images = one_layer(solid_sprite(1, 1, Rgba(255, 0, 0, 128)));
    let canvas = render_images(&skin, &images, 4, 2, &Frame::at(0.0));
    let expected = mix(skin.colors.background, Rgb(255, 0, 0), 128.0 / 255.0);
    assert_eq!(canvas.get(0, 0), expected);
}

#[test]
fn animation_frame_follows_fps_and_the_clock() {
    let skin = image_skin(vec![Layer::Image(ImageLayer {
        fps: 2.0,
        frames: 2,
        ..image_layer()
    })]);
    let images = one_layer(rgba_sprite(1, 1, vec![vec![RED], vec![BLUE]]));
    let color_at = |t: f32| render_images(&skin, &images, 4, 2, &Frame::at(t)).get(0, 0);
    assert_eq!(color_at(0.0), as_rgb(RED));
    assert_eq!(color_at(0.55), as_rgb(BLUE));
    assert_eq!(color_at(1.05), as_rgb(RED));
}

#[test]
fn zero_fps_holds_the_first_frame() {
    let skin = image_skin(vec![Layer::Image(ImageLayer {
        fps: 0.0,
        frames: 2,
        ..image_layer()
    })]);
    let images = one_layer(rgba_sprite(1, 1, vec![vec![RED], vec![BLUE]]));
    let canvas = render_images(&skin, &images, 4, 2, &Frame::at(9.0));
    assert_eq!(canvas.get(0, 0), as_rgb(RED));
}

#[test]
fn scroll_wraps_around_the_sprite() {
    let skin = image_skin(vec![Layer::Image(ImageLayer {
        scroll: [2.0, 0.0],
        ..image_layer()
    })]);
    let images = one_layer(rgba_sprite(2, 1, vec![vec![RED, BLUE]]));
    let row_at = |t: f32| -> Vec<Rgb> {
        let canvas = render_images(&skin, &images, 6, 2, &Frame::at(t));
        (0..6).map(|x| canvas.get(x, 0)).collect()
    };
    let (red, blue) = (as_rgb(RED), as_rgb(BLUE));
    assert_eq!(row_at(0.0), vec![red, blue, red, blue, red, blue]);
    assert_eq!(row_at(0.5), vec![blue, red, blue, red, blue, red]);
    assert_eq!(row_at(1.0), row_at(0.0));
    assert_eq!(row_at(-0.5), row_at(0.5));
}

#[test]
fn still_images_are_not_tiled() {
    let skin = image_skin(vec![Layer::Image(image_layer())]);
    let images = one_layer(rgba_sprite(2, 1, vec![vec![RED, BLUE]]));
    let canvas = render_images(&skin, &images, 6, 2, &Frame::at(3.0));
    assert_eq!(canvas.get(2, 0), skin.colors.background);
}

#[test]
fn parallax_follows_the_camera() {
    let sprite_row = |parallax: f32| -> usize {
        let skin = image_skin(vec![Layer::Image(ImageLayer {
            anchor: Anchor::Bottom,
            parallax,
            ..image_layer()
        })]);
        let images = one_layer(solid_sprite(1, 1, RED));
        let frame = Frame {
            cam: 4,
            ..Frame::at(0.0)
        };
        let canvas = render_images(&skin, &images, 5, 4, &frame);
        (0..canvas.h)
            .find(|y| canvas.get(2, *y) == as_rgb(RED))
            .expect("sprite on screen")
    };
    assert_eq!(sprite_row(0.0), 7);
    assert_eq!(sprite_row(1.0), 3);
    assert_eq!(sprite_row(0.5), 5);
}

#[test]
fn fade_darkens_image_layers() {
    let skin = image_skin(vec![Layer::Image(image_layer())]);
    let images = one_layer(solid_sprite(4, 4, RED));
    let frame = Frame {
        fade: 1.0,
        ..Frame::at(0.0)
    };
    let canvas = render_images(&skin, &images, 6, 3, &frame);
    assert_eq!(canvas.get(0, 0), Rgb(0, 0, 0));
    let half = Frame {
        fade: 0.5,
        ..Frame::at(0.0)
    };
    let canvas = render_images(&skin, &images, 6, 3, &half);
    assert_eq!(canvas.get(0, 0), mix(as_rgb(RED), Rgb(0, 0, 0), 0.5));
}

#[test]
fn a_layer_without_a_sprite_is_skipped() {
    let skin = image_skin(vec![Layer::Image(image_layer())]);
    let images = ImageSet {
        layers: vec![None],
        ..ImageSet::default()
    };
    let canvas = render_images(&skin, &images, 6, 3, &Frame::at(0.0));
    assert_eq!(canvas.get(0, 0), skin.colors.background);
    render_images(&skin, &ImageSet::default(), 6, 3, &Frame::at(0.0));
}

#[test]
fn huge_sprites_are_clipped_to_the_canvas() {
    let skin = image_skin(vec![Layer::Image(ImageLayer {
        scroll: [5.0, 5.0],
        ..image_layer()
    })]);
    let images = one_layer(solid_sprite(2048, 2048, RED));
    let canvas = render_images(&skin, &images, 20, 5, &Frame::at(1.0));
    assert_eq!(canvas.get(19, 9), as_rgb(RED));
}

#[test]
fn header_image_replaces_the_layers() {
    let skin = builtin_skin();
    let images = ImageSet {
        header: Some(solid_sprite(2, 2, RED)),
        ..ImageSet::default()
    };
    let canvas = render_images(&skin, &images, 10, 4, &Frame::at(2.0));
    assert_eq!(canvas.get(4, 3), as_rgb(RED));
    assert_eq!(canvas.get(5, 4), as_rgb(RED));
    assert_eq!(canvas.get(0, 0), skin.colors.background);
    assert_eq!(canvas.get(9, 7), skin.colors.background);
}

#[test]
fn title_image_replaces_the_pixel_font() {
    let skin = image_skin(vec![Layer::Title { chrome: vec![] }]);
    let images = ImageSet {
        title: Some(solid_sprite(4, 2, RED)),
        ..ImageSet::default()
    };
    let canvas = render_images(&skin, &images, 20, 8, &Frame::at(2.0));
    let red_pixels: Vec<(usize, usize)> = (0..canvas.h)
        .flat_map(|y| (0..canvas.w).map(move |x| (x, y)))
        .filter(|(x, y)| canvas.get(*x, *y) != skin.colors.background)
        .collect();
    assert_eq!(red_pixels.len(), 8);
    assert!(
        red_pixels
            .iter()
            .all(|(x, y)| canvas.get(*x, *y) == as_rgb(RED))
    );
    let columns: Vec<usize> = red_pixels.iter().map(|(x, _)| *x).collect();
    assert_eq!(columns.iter().min(), Some(&8));
    assert_eq!(columns.iter().max(), Some(&11));
}

#[test]
fn title_image_fades_in_with_the_letters() {
    let skin = image_skin(vec![Layer::Title { chrome: vec![] }]);
    let images = ImageSet {
        title: Some(solid_sprite(4, 2, RED)),
        ..ImageSet::default()
    };
    let hidden = Frame {
        title_alpha: vec![0.0, 0.0],
        ..Frame::at(2.0)
    };
    let canvas = render_images(&skin, &images, 20, 8, &hidden);
    for y in 0..canvas.h {
        for x in 0..canvas.w {
            assert_eq!(canvas.get(x, y), skin.colors.background);
        }
    }
}

fn differing_rows(a: &Canvas, b: &Canvas) -> Vec<usize> {
    (0..a.h)
        .filter(|y| (0..a.w).any(|x| a.get(x, *y) != b.get(x, *y)))
        .collect()
}

fn assert_two_line_title_is_centered(width: usize, rows: usize) {
    let frame = Frame::at(2.0);
    let blank = render_with(&skin_with_title(""), width, rows, &frame);
    let both = render_with(&skin_with_title("CLAUDE\nLAUNCHER"), width, rows, &frame);
    let upper = render_with(&skin_with_title("CLAUDE"), width, rows, &frame);
    let wide = render_with(&skin_with_title("LAUNCHER"), width, rows, &frame);
    let columns = differing_columns(&both, &blank);
    let off_center = (columns[0] + columns[columns.len() - 1] + 1) as isize - width as isize;
    assert!(off_center.abs() <= 1, "off by {off_center} at {width}");
    assert_eq!(columns, differing_columns(&wide, &blank));
    let upper_columns = differing_columns(&upper, &blank);
    let upper_off =
        (upper_columns[0] + upper_columns[upper_columns.len() - 1] + 1) as isize - width as isize;
    assert!(upper_off.abs() <= 1, "first line off by {upper_off}");
    let rows_both = differing_rows(&both, &blank);
    let rows_upper = differing_rows(&upper, &blank);
    assert!(rows_both.len() > rows_upper.len(), "{rows_both:?}");
    assert_eq!(rows_both[0], rows_upper[0]);
}

#[test]
fn two_line_title_renders_both_lines_centered() {
    assert_two_line_title_is_centered(120, 30);
    assert_two_line_title_is_centered(80, 20);
}

#[test]
fn single_line_title_keeps_todays_placement() {
    let frame = Frame::at(2.0);
    let blank = render_with(&skin_with_title(""), 120, 30, &frame);
    let upper = render_with(&skin_with_title("CLAUDE"), 120, 30, &frame);
    let columns = differing_columns(&upper, &blank);
    let rows = differing_rows(&upper, &blank);
    assert_eq!((columns[0], columns[columns.len() - 1]), (20, 100));
    assert_eq!((rows[0], rows[rows.len() - 1]), (1, 15));
}

#[test]
fn two_line_title_shifts_up_to_stay_on_a_short_scene() {
    let frame = Frame::at(2.0);
    let blank = render_with(&skin_with_title(""), 34, 8, &frame);
    let both = render_with(&skin_with_title("AB\nCD"), 34, 8, &frame);
    let rows = differing_rows(&both, &blank);
    assert_eq!(rows[0], 1);
    assert!(rows[rows.len() - 1] < both.h, "{rows:?}");
}

#[test]
fn wide_title_keeps_a_margin_before_it_drops_to_scale_one() {
    let frame = Frame::at(2.0);
    let blank = render_with(&skin_with_title(""), 110, 30, &frame);
    let wide = render_with(&skin_with_title("LAUNCHER"), 110, 30, &frame);
    let columns = differing_columns(&wide, &blank);
    let width = columns[columns.len() - 1] - columns[0] + 1;
    assert!(width < 108, "still drawn at scale 2: {width}");
    assert!(columns[0] >= 4, "no margin: {columns:?}");
}
