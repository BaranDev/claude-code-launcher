use crate::color::Rgb;

use super::*;

fn issue_for<'a>(issues: &'a [SkinIssue], path: &str) -> &'a SkinIssue {
    issues
        .iter()
        .find(|found| found.path == path)
        .unwrap_or_else(|| panic!("no issue at {path}: {issues:?}"))
}

#[test]
fn builtin_skin_parses_without_issues() {
    let (skin, issues) = parse_skin(BUILTIN_SKIN_TOML, None);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(skin.layers.len(), 8);
}

#[test]
fn empty_file_equals_builtin_defaults() {
    let (empty, issues) = parse_skin("", None);
    let builtin = builtin_skin();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(empty.colors, builtin.colors);
    assert_eq!(empty.text, builtin.text);
    let mut explicit = empty.logo.clone();
    explicit.is_file_explicit = builtin.logo.is_file_explicit;
    assert_eq!(explicit, builtin.logo);
    assert_eq!(empty.layers, builtin.layers);
    assert_eq!(builtin.dir, None);
}

#[test]
fn bad_values_fall_back_with_issue() {
    let (skin, issues) = parse_skin("[colors]\ntext = \"pink\"\naccent = \"#000000\"\n", None);
    assert_eq!(skin.colors.text, Colors::default().text);
    assert_eq!(skin.colors.accent, Rgb(0, 0, 0));
    issue_for(&issues, "colors.text");
}

#[test]
fn unknown_key_suggests_fix() {
    let (_, issues) = parse_skin("[colour]\ntext = \"#FFFFFF\"\n", None);
    assert!(
        issue_for(&issues, "colour")
            .message
            .contains("did you mean `colors`")
    );
    let (_, issues) = parse_skin("[colors]\nbackgrund = \"#000000\"\n", None);
    assert!(
        issue_for(&issues, "colors.backgrund")
            .message
            .contains("did you mean `background`")
    );
}

#[test]
fn parses_image_layer() {
    let text = "[[layer]]\ntype = \"image\"\nfile = \"ship.png\"\nscale = 2.5\nframes = 4\nanchor = \"bottom-left\"\n";
    let (skin, issues) = parse_skin(text, None);
    assert!(issues.is_empty(), "{issues:?}");
    let Layer::Image(image) = &skin.layers[0] else {
        panic!("expected an image layer");
    };
    assert_eq!(image.scale, Scale::Factor(2.5));
    assert_eq!(image.frames, 4);
    assert_eq!(image.anchor, Anchor::BottomLeft);
    assert_eq!(image.file, "ship.png");
}

#[test]
fn scale_accepts_names_and_rejects_nonsense() {
    let named = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = \"fill\"\n";
    let Layer::Image(image) = &parse_skin(named, None).0.layers[0] else {
        panic!("expected an image layer");
    };
    assert_eq!(image.scale, Scale::Fill);
    let bad = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = \"huge\"\n";
    let (skin, issues) = parse_skin(bad, None);
    issue_for(&issues, "layer[0].scale");
    let Layer::Image(image) = &skin.layers[0] else {
        panic!("expected an image layer");
    };
    assert_eq!(image.scale, Scale::Pixel);
}

#[test]
fn huge_scale_factors_are_capped_with_an_issue() {
    let text = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nscale = 1000\n";
    let (skin, issues) = parse_skin(text, None);
    issue_for(&issues, "layer[0].scale");
    let Layer::Image(image) = &skin.layers[0] else {
        panic!("expected an image layer");
    };
    assert_eq!(image.scale, Scale::Factor(64.0));
}

#[test]
fn logo_size_is_clamped() {
    let (skin, issues) = parse_skin("[logo]\nsize = 64\n", None);
    assert_eq!(skin.logo.size, 20);
    issue_for(&issues, "logo.size");
}

#[test]
fn rejects_escaping_paths() {
    let dir = tempfile::tempdir().unwrap();
    assert!(resolve_skin_path(dir.path(), "../x.png").is_err());
    assert!(resolve_skin_path(dir.path(), "a/../../x.png").is_err());
    assert!(resolve_skin_path(dir.path(), "C:/Windows/win.ini").is_err());
    assert!(resolve_skin_path(dir.path(), "/etc/passwd").is_err());
    assert!(resolve_skin_path(dir.path(), "\\x.png").is_err());
}

#[test]
fn resolves_files_inside_the_skin_folder() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("art")).unwrap();
    std::fs::write(dir.path().join("art").join("ship.png"), b"x").unwrap();
    let resolved = resolve_skin_path(dir.path(), "art/ship.png").unwrap();
    assert!(resolved.ends_with("ship.png"));
    assert!(resolve_skin_path(dir.path(), "missing.png").is_err());
}

#[test]
fn too_many_layers_is_an_issue() {
    let text = "[[layer]]\ntype = \"title\"\n".repeat(33);
    let (skin, issues) = parse_skin(&text, None);
    assert_eq!(skin.layers.len(), 32);
    issue_for(&issues, "layer");
}

#[test]
fn broken_layers_are_skipped_with_issues() {
    let text = "[[layer]]\ntype = \"sunn\"\n[[layer]]\ntype = \"image\"\n[[layer]]\nsize = 1\n[[layer]]\ntype = \"sun\"\nsize = \"big\"\nstripes = false\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.layers.len(), 1);
    assert!(
        issue_for(&issues, "layer[0].type")
            .message
            .contains("did you mean `sun`")
    );
    issue_for(&issues, "layer[1]");
    issue_for(&issues, "layer[2]");
    issue_for(&issues, "layer[3].size");
    let Layer::Sun { size, stripes, .. } = &skin.layers[0] else {
        panic!("expected a sun layer");
    };
    assert_eq!(*size, 0.14);
    assert!(!stripes);
}

#[test]
fn empty_gradient_falls_back_with_issue() {
    let (skin, issues) = parse_skin(
        "[colors]\nneon = []\n[[layer]]\ntype = \"sky\"\ncolors = []\n",
        None,
    );
    assert_eq!(skin.colors.neon, Colors::default().neon);
    issue_for(&issues, "colors.neon");
    assert_eq!(skin.layers[0], builtin_skin().layers[0]);
    issue_for(&issues, "layer[0].colors");
}

#[test]
fn zero_frames_is_clamped_to_one() {
    let text = "[[layer]]\ntype = \"image\"\nfile = \"a.png\"\nframes = 0\n[[layer]]\ntype = \"image\"\nfile = \"b.png\"\nframes = 500\n";
    let (skin, issues) = parse_skin(text, None);
    let frames: Vec<u32> = skin
        .layers
        .iter()
        .map(|layer| match layer {
            Layer::Image(image) => image.frames,
            _ => 0,
        })
        .collect();
    assert_eq!(frames, vec![1, 64]);
    issue_for(&issues, "layer[0].frames");
    issue_for(&issues, "layer[1].frames");
}

#[test]
fn not_a_number_falls_back_to_default() {
    let (skin, issues) = parse_skin("[scene]\nhorizon = nan\n", None);
    assert_eq!(skin.scene.horizon, 0.62);
    issue_for(&issues, "scene.horizon");
    let (skin, _) = parse_skin("[scene]\nhorizon = 7.0\n", None);
    assert_eq!(skin.scene.horizon, 1.0);
}

#[test]
fn zero_meteor_interval_is_clamped() {
    let (skin, issues) = parse_skin("[[layer]]\ntype = \"meteors\"\nevery_s = 0\n", None);
    let Layer::Meteors { every_s, .. } = &skin.layers[0] else {
        panic!("expected a meteors layer");
    };
    assert!(*every_s > 0.0);
    issue_for(&issues, "layer[0].every_s");
}

#[test]
fn negative_numbers_are_clamped() {
    let text =
        "[[layer]]\ntype = \"grid\"\nspeed = -3\n[[layer]]\ntype = \"stars\"\ndensity = -1\n";
    let (skin, issues) = parse_skin(text, None);
    assert!(matches!(skin.layers[0], Layer::Grid { speed, .. } if speed == 0.0));
    assert!(matches!(skin.layers[1], Layer::Stars { density, .. } if density == 0.0));
    issue_for(&issues, "layer[0].speed");
    issue_for(&issues, "layer[1].density");
}

#[test]
fn title_chrome_and_shadow_are_skinnable() {
    let text = "[colors]\nshadow = \"#000000\"\n[[layer]]\ntype = \"title\"\nchrome = [\"#FF0000\", \"#0000FF\"]\n[[layer]]\ntype = \"title\"\nchrome = []\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.colors.shadow, Rgb(0, 0, 0));
    assert_eq!(
        skin.layers[0],
        Layer::Title {
            chrome: vec![Rgb(255, 0, 0), Rgb(0, 0, 255)]
        }
    );
    assert_eq!(skin.layers[1], builtin_skin().layers[7]);
    issue_for(&issues, "layer[1].chrome");
    assert_eq!(Colors::default().shadow, Rgb(14, 3, 30));
}

#[test]
fn invalid_toml_gives_the_default_skin_and_one_issue() {
    let (skin, issues) = parse_skin("[colors\n", None);
    assert_eq!(issues.len(), 1);
    assert_eq!(skin.layers, builtin_skin().layers);
}

#[test]
fn intro_colors_default_to_todays_values() {
    let (skin, issues) = parse_skin("", None);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(
        skin.intro_colors.status,
        vec![Rgb(132, 139, 189), Rgb(185, 103, 255)]
    );
    assert_eq!(
        skin.intro_colors.greeting,
        vec![Rgb(54, 249, 246), Rgb(255, 255, 255), Rgb(255, 42, 109)]
    );
    assert_eq!(
        skin.intro_colors.prompt,
        vec![Rgb(73, 84, 149), Rgb(255, 42, 109)]
    );
}

#[test]
fn intro_colors_parse_and_validate() {
    let text = "[intro.colors]\nstatus = [\"#000001\", \"#000002\"]\ngreeting = [\"#000003\", \"#000004\"]\nprompt = [\"#000005\", \"#000006\"]\n";
    let (skin, issues) = parse_skin(text, None);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(skin.intro_colors.status, vec![Rgb(0, 0, 1), Rgb(0, 0, 2)]);
    assert_eq!(skin.intro_colors.greeting, vec![Rgb(0, 0, 3), Rgb(0, 0, 4)]);
    assert_eq!(skin.intro_colors.prompt, vec![Rgb(0, 0, 5), Rgb(0, 0, 6)]);
    let bad = "[intro.colors]\nstatus = [\"pink\", \"#000002\"]\ngreeting = [\"#000003\"]\nprompt = [\"#000001\", \"#000002\", \"#000003\"]\nextra = []\n";
    let (skin, issues) = parse_skin(bad, None);
    issue_for(&issues, "intro.colors.status");
    issue_for(&issues, "intro.colors.greeting");
    issue_for(&issues, "intro.colors.prompt");
    issue_for(&issues, "intro.colors.extra");
    assert_eq!(skin.intro_colors, parse_skin("", None).0.intro_colors);
}

#[test]
fn layer_shading_colors_default_and_parse() {
    let (skin, issues) = parse_skin(
        "[[layer]]\ntype = \"meteors\"\n[[layer]]\ntype = \"mountains\"\n",
        None,
    );
    assert!(issues.is_empty(), "{issues:?}");
    assert!(matches!(skin.layers[0], Layer::Meteors { trail, .. } if trail == Rgb(54, 249, 246)));
    assert!(matches!(skin.layers[1], Layer::Mountains { shade, .. } if shade == Rgb(8, 2, 22)));
    let text = "[[layer]]\ntype = \"meteors\"\ntrail = \"#FF0000\"\n[[layer]]\ntype = \"mountains\"\nshade = \"#00FF00\"\n";
    let (skin, issues) = parse_skin(text, None);
    assert!(issues.is_empty(), "{issues:?}");
    assert!(matches!(skin.layers[0], Layer::Meteors { trail, .. } if trail == Rgb(255, 0, 0)));
    assert!(matches!(skin.layers[1], Layer::Mountains { shade, .. } if shade == Rgb(0, 255, 0)));
}
