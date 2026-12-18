use crate::canvas::Canvas;
use crate::color::{Rgb, mix, ramp};
use crate::skin::Sprite;
use crate::term::{Painter, RESET};

fn find_canvas_cell(
    canvas: &Canvas,
    x: i32,
    y: i32,
    dx: usize,
    dy: usize,
) -> Option<(usize, usize)> {
    let cell_x = i64::from(x) + dx as i64;
    let cell_y = i64::from(y) + dy as i64;
    let inside = (0..canvas.w as i64).contains(&cell_x) && (0..canvas.h as i64).contains(&cell_y);
    inside.then_some((cell_x as usize, cell_y as usize))
}

fn pick_logo_color(logo: &Sprite, tint: &[Rgb], x: usize, y: usize) -> Rgb {
    if !tint.is_empty() {
        return ramp(tint, y as f32 / (logo.h.max(2) - 1) as f32);
    }
    let pixel = logo.frames[0][y * logo.w + x];
    Rgb(pixel.0, pixel.1, pixel.2)
}

pub fn draw_logo(
    canvas: &mut Canvas,
    logo: &Sprite,
    x: i32,
    y: i32,
    alpha: f32,
    tint: &[Rgb],
    shadow: Option<Rgb>,
) {
    let Some(pixels) = logo.frames.first() else {
        return;
    };
    let center_x = (logo.w as f32 - 1.0) / 2.0;
    let center_y = (logo.h as f32 - 1.0) / 2.0;
    let radius_squared = (logo.w * logo.h) as f32 / 5.0;
    for py in 0..logo.h {
        for px in 0..logo.w {
            let Some((cell_x, cell_y)) = find_canvas_cell(canvas, x, y, px, py) else {
                continue;
            };
            let mut color = canvas.get(cell_x, cell_y);
            let distance_squared = (px as f32 - center_x).powi(2) + (py as f32 - center_y).powi(2);
            let disc_color = shadow.filter(|_| distance_squared <= radius_squared);
            if let Some(disc_color) = disc_color {
                color = mix(color, disc_color, alpha * 0.9);
            }
            let coverage = f32::from(pixels[py * logo.w + px].3) / 255.0;
            let ink = pick_logo_color(logo, tint, px, py);
            canvas.set(cell_x, cell_y, mix(color, ink, alpha * coverage));
        }
    }
}

fn find_ink_at(logo: &Sprite, tint: &[Rgb], x: usize, y: usize) -> Option<Rgb> {
    if y >= logo.h || logo.frames[0][y * logo.w + x].3 == 0 {
        return None;
    }
    Some(pick_logo_color(logo, tint, x, y))
}

fn ascii_cell(top: Option<Rgb>, bottom: Option<Rgb>, backdrop: Rgb, painter: &Painter) -> String {
    if top.is_none() && bottom.is_none() {
        return "\x1b[49m ".to_string();
    }
    let blended = mix(top.unwrap_or(backdrop), bottom.unwrap_or(backdrop), 0.5);
    format!("{} ", painter.bg(blended))
}

fn logo_cell(top: Option<Rgb>, bottom: Option<Rgb>, backdrop: Rgb, painter: &Painter) -> String {
    if !painter.is_unicode() {
        return ascii_cell(top, bottom, backdrop, painter);
    }
    match (top, bottom) {
        (Some(upper), Some(lower)) => format!("{}{}▀", painter.bg(lower), painter.fg(upper)),
        (Some(upper), None) => format!("\x1b[49m{}▀", painter.fg(upper)),
        (None, Some(lower)) => format!("\x1b[49m{}▄", painter.fg(lower)),
        (None, None) => "\x1b[49m ".to_string(),
    }
}

pub fn logo_cells(logo: &Sprite, tint: &[Rgb], backdrop: Rgb, painter: &Painter) -> Vec<String> {
    if logo.frames.is_empty() {
        return Vec::new();
    }
    (0..logo.h.div_ceil(2))
        .map(|row| {
            let cells: String = (0..logo.w)
                .map(|x| {
                    let top = find_ink_at(logo, tint, x, row * 2);
                    let bottom = find_ink_at(logo, tint, x, row * 2 + 1);
                    logo_cell(top, bottom, backdrop, painter)
                })
                .collect();
            format!("{cells}{RESET}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{Rgb, mix, ramp};
    use crate::skin::{Rgba, Sprite};
    use crate::term::{ColorMode, Painter, RESET};

    const GITHUB: [&str; 10] = [
        "0009999000",
        "0999999990",
        "0900990090",
        "9900000099",
        "9900000099",
        "9900000099",
        "9990000999",
        "0999009990",
        "0990009990",
        "0099009000",
    ];
    const BACKDROP: Rgb = Rgb(26, 21, 40);
    const SHADOW: Rgb = Rgb(14, 3, 30);
    const WHITE: Rgba = Rgba(255, 255, 255, 255);

    fn github_logo() -> Sprite {
        let pixels = GITHUB
            .iter()
            .flat_map(|row| row.chars())
            .map(|mark| if mark == '9' { WHITE } else { Rgba(0, 0, 0, 0) })
            .collect();
        Sprite {
            w: 10,
            h: 10,
            frames: vec![pixels],
        }
    }

    fn neon() -> Vec<Rgb> {
        vec![Rgb(255, 42, 109), Rgb(185, 103, 255), Rgb(54, 249, 246)]
    }

    fn unicode_painter() -> Painter {
        Painter::new(ColorMode::TrueColor, true)
    }

    fn oracle_cell(painter: &Painter, top: bool, bottom: bool, tc: Rgb, bc: Rgb) -> String {
        match (top, bottom) {
            (true, true) => format!("{}{}▀", painter.bg(bc), painter.fg(tc)),
            (true, false) => format!("\x1b[49m{}▀", painter.fg(tc)),
            (false, true) => format!("\x1b[49m{}▄", painter.fg(bc)),
            (false, false) => "\x1b[49m ".to_string(),
        }
    }

    fn oracle_line(painter: &Painter, row: usize, tint: &[Rgb]) -> String {
        let tc = ramp(tint, (2 * row) as f32 / 9.0);
        let bc = ramp(tint, (2 * row + 1) as f32 / 9.0);
        let tops = GITHUB[2 * row].as_bytes();
        let bottoms = GITHUB[2 * row + 1].as_bytes();
        let cells: String = tops
            .iter()
            .zip(bottoms)
            .map(|(top, bottom)| oracle_cell(painter, *top == b'9', *bottom == b'9', tc, bc))
            .collect();
        format!("{cells}{RESET}")
    }

    #[test]
    fn cells_match_the_python_mark_in_unicode() {
        let painter = unicode_painter();
        let lines = logo_cells(&github_logo(), &neon(), BACKDROP, &painter);
        assert_eq!(lines.len(), 5);
        for (row, line) in lines.iter().enumerate() {
            assert_eq!(line, &oracle_line(&painter, row, &neon()), "row {row}");
        }
    }

    #[test]
    fn ascii_path_paints_background_blocks() {
        let painter = Painter::new(ColorMode::TrueColor, false);
        let tint = neon();
        let lines = logo_cells(&github_logo(), &tint, BACKDROP, &painter);
        let tc = ramp(&tint, 0.0);
        let bc = ramp(&tint, 1.0 / 9.0);
        let both = format!("{} ", painter.bg(mix(tc, bc, 0.5)));
        let bottom_only = format!("{} ", painter.bg(mix(BACKDROP, bc, 0.5)));
        let neither = "\x1b[49m ".to_string();
        let expected: String = [
            &neither,
            &bottom_only,
            &bottom_only,
            &both,
            &both,
            &both,
            &both,
            &bottom_only,
            &bottom_only,
            &neither,
        ]
        .iter()
        .map(|cell| cell.as_str())
        .collect();
        assert_eq!(lines[0], format!("{expected}{RESET}"));
    }

    #[test]
    fn without_a_tint_the_pixels_keep_their_own_colors() {
        let painter = unicode_painter();
        let logo = Sprite {
            w: 1,
            h: 2,
            frames: vec![vec![Rgba(255, 0, 0, 255), Rgba(0, 0, 255, 255)]],
        };
        let lines = logo_cells(&logo, &[], BACKDROP, &painter);
        let expected = format!(
            "{}{}▀{RESET}",
            painter.bg(Rgb(0, 0, 255)),
            painter.fg(Rgb(255, 0, 0))
        );
        assert_eq!(lines, vec![expected]);
    }

    #[test]
    fn odd_heights_still_draw_the_last_row() {
        let painter = unicode_painter();
        let logo = Sprite {
            w: 1,
            h: 3,
            frames: vec![vec![WHITE; 3]],
        };
        assert_eq!(logo_cells(&logo, &neon(), BACKDROP, &painter).len(), 2);
    }

    fn blank_canvas() -> Canvas {
        Canvas::new(20, 20, BACKDROP)
    }

    #[test]
    fn draw_logo_tints_rows_with_the_gradient() {
        let mut canvas = blank_canvas();
        draw_logo(&mut canvas, &github_logo(), 3, 4, 1.0, &neon(), None);
        assert_eq!(canvas.get(3 + 3, 4), ramp(&neon(), 0.0));
        assert_eq!(canvas.get(3 + 1, 4 + 3), ramp(&neon(), 3.0 / 9.0));
        assert_eq!(canvas.get(3, 4), BACKDROP);
    }

    #[test]
    fn draw_logo_without_a_tint_uses_pixel_colors() {
        let mut canvas = blank_canvas();
        let logo = Sprite {
            w: 1,
            h: 1,
            frames: vec![vec![Rgba(10, 200, 30, 255)]],
        };
        draw_logo(&mut canvas, &logo, 5, 5, 1.0, &[], None);
        assert_eq!(canvas.get(5, 5), Rgb(10, 200, 30));
    }

    #[test]
    fn alpha_zero_leaves_the_canvas_alone() {
        let mut canvas = blank_canvas();
        draw_logo(
            &mut canvas,
            &github_logo(),
            3,
            4,
            0.0,
            &neon(),
            Some(SHADOW),
        );
        for y in 0..20 {
            for x in 0..20 {
                assert_eq!(canvas.get(x, y), BACKDROP);
            }
        }
    }

    #[test]
    fn shadow_darkens_a_disc_behind_the_mark() {
        let mut with_shadow = blank_canvas();
        let mut without = blank_canvas();
        draw_logo(
            &mut with_shadow,
            &github_logo(),
            5,
            5,
            1.0,
            &neon(),
            Some(SHADOW),
        );
        draw_logo(&mut without, &github_logo(), 5, 5, 1.0, &neon(), None);
        assert_eq!(without.get(5 + 4, 5 + 5), BACKDROP);
        let Rgb(r, g, b) = with_shadow.get(5 + 4, 5 + 5);
        assert!(r < BACKDROP.0 && g < BACKDROP.1, "{r} {g} {b}");
        assert_eq!(with_shadow.get(5, 5), BACKDROP);
    }

    #[test]
    fn the_shadow_uses_the_color_it_is_given() {
        let mut canvas = blank_canvas();
        let red = Rgb(200, 0, 0);
        draw_logo(&mut canvas, &github_logo(), 5, 5, 1.0, &neon(), Some(red));
        let Rgb(r, g, b) = canvas.get(5 + 4, 5 + 5);
        assert_eq!((r, g), (182, 2));
        assert!((3..=4).contains(&b), "{b}");
    }

    #[test]
    fn drawing_past_the_edges_is_clipped() {
        let mut canvas = blank_canvas();
        draw_logo(
            &mut canvas,
            &github_logo(),
            -3,
            -3,
            1.0,
            &neon(),
            Some(SHADOW),
        );
        draw_logo(
            &mut canvas,
            &github_logo(),
            15,
            15,
            1.0,
            &neon(),
            Some(SHADOW),
        );
        draw_logo(
            &mut canvas,
            &github_logo(),
            i32::MAX,
            i32::MIN,
            1.0,
            &neon(),
            Some(SHADOW),
        );
    }
}
