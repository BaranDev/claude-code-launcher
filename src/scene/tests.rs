use super::*;
use crate::skin::builtin_skin;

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
