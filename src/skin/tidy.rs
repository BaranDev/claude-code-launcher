use crate::color::Rgb;

use super::{
    Colors, ImageLayer, Layer, Logo, MAX_LIST_ITEMS, Scale, SceneSettings, SkinIssue, issue,
    join_path, model,
};

const MAX_LOGO_SIZE: u8 = 20;

pub(super) fn tidy_logo(mut logo: Logo, issues: &mut Vec<SkinIssue>) -> Logo {
    if logo.file.as_deref() == Some("") {
        logo.file = None;
    }
    let clamped = logo.size.clamp(1, MAX_LOGO_SIZE);
    if clamped != logo.size {
        issues.push(issue(
            "logo.size",
            format!(
                "{} is out of range, using {clamped} (allowed 1 to {MAX_LOGO_SIZE})",
                logo.size
            ),
        ));
        logo.size = clamped;
    }
    logo
}

pub(super) fn fix_number(
    value: &mut f32,
    default: f32,
    range: (f32, f32),
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    if !value.is_finite() {
        issues.push(issue(path, format!("not a usable number, using {default}")));
        *value = default;
        return;
    }
    let clamped = value.clamp(range.0, range.1);
    if clamped != *value {
        issues.push(issue(
            path,
            format!(
                "{value} is out of range, using {clamped} (allowed {} to {})",
                range.0, range.1
            ),
        ));
        *value = clamped;
    }
}

pub(super) fn cap_list<T>(items: &mut Vec<T>, path: &str, issues: &mut Vec<SkinIssue>) {
    if items.len() <= MAX_LIST_ITEMS {
        return;
    }
    issues.push(issue(
        path,
        format!(
            "has {} items, using the first {MAX_LIST_ITEMS}",
            items.len()
        ),
    ));
    items.truncate(MAX_LIST_ITEMS);
}

pub(super) fn fix_gradient(
    colors: &mut Vec<Rgb>,
    default: Vec<Rgb>,
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    cap_list(colors, path, issues);
    if colors.is_empty() {
        issues.push(issue(
            path,
            "needs at least one color, using the default".to_string(),
        ));
        *colors = default;
    }
}

pub(super) fn tidy_colors(mut colors: Colors, issues: &mut Vec<SkinIssue>) -> Colors {
    fix_gradient(
        &mut colors.neon,
        Colors::default().neon,
        "colors.neon",
        issues,
    );
    fix_gradient(
        &mut colors.project,
        Colors::default().project,
        "colors.project",
        issues,
    );
    colors
}

pub(super) fn tidy_scene(mut scene: SceneSettings, issues: &mut Vec<SkinIssue>) -> SceneSettings {
    fix_number(
        &mut scene.horizon,
        0.62,
        (0.0, 1.0),
        "scene.horizon",
        issues,
    );
    scene
}

pub(super) fn tidy_layer(mut layer: Layer, path: &str, issues: &mut Vec<SkinIssue>) -> Layer {
    let at = |key: &str| join_path(path, key);
    match &mut layer {
        Layer::Sky { colors } => fix_gradient(colors, model::sky_colors(), &at("colors"), issues),
        Layer::Stars {
            density,
            twinkle,
            parallax,
        } => {
            fix_number(density, 1.0, (0.0, 10.0), &at("density"), issues);
            fix_number(twinkle, 0.45, (0.0, 1.0), &at("twinkle"), issues);
            fix_number(parallax, 0.3, (0.0, 1.0), &at("parallax"), issues);
        }
        Layer::Meteors {
            every_s, parallax, ..
        } => {
            fix_number(every_s, 2.6, (0.1, 3600.0), &at("every_s"), issues);
            fix_number(parallax, 0.3, (0.0, 1.0), &at("parallax"), issues);
        }
        Layer::Sun { size, colors, .. } => {
            fix_number(size, 0.14, (0.01, 1.0), &at("size"), issues);
            fix_gradient(colors, model::sun_colors(), &at("colors"), issues);
        }
        Layer::Mountains { peaks, .. } => {
            cap_list(peaks, &at("peaks"), issues);
            for peak in peaks.iter_mut().flatten() {
                fix_number(peak, 0.0, (0.0, 1.0), &at("peaks"), issues);
            }
        }
        Layer::Grid { floor, speed, .. } => {
            fix_gradient(floor, model::floor_colors(), &at("floor"), issues);
            fix_number(speed, 1.6, (0.0, 20.0), &at("speed"), issues);
        }
        Layer::Title { chrome } => {
            fix_gradient(chrome, model::chrome_colors(), &at("chrome"), issues)
        }
        Layer::Image(image) => tidy_image(image, path, issues),
        Layer::Horizon { .. } => {}
    }
    layer
}

pub(super) fn tidy_image(image: &mut ImageLayer, path: &str, issues: &mut Vec<SkinIssue>) {
    if let Scale::Factor(factor) = image.scale
        && factor > 64.0
    {
        issues.push(issue(
            &join_path(path, "scale"),
            format!("{factor} is too large, using 64"),
        ));
        image.scale = Scale::Factor(64.0);
    }
    let frames = image.frames.clamp(1, 64);
    if frames != image.frames {
        issues.push(issue(
            &join_path(path, "frames"),
            format!(
                "{} is out of range, using {frames} (allowed 1 to 64)",
                image.frames
            ),
        ));
        image.frames = frames;
    }
    fix_number(
        &mut image.fps,
        8.0,
        (1.0, 60.0),
        &join_path(path, "fps"),
        issues,
    );
    fix_number(
        &mut image.parallax,
        1.0,
        (0.0, 1.0),
        &join_path(path, "parallax"),
        issues,
    );
    for speed in &mut image.scroll {
        fix_number(
            speed,
            0.0,
            (-10000.0, 10000.0),
            &join_path(path, "scroll"),
            issues,
        );
    }
}
