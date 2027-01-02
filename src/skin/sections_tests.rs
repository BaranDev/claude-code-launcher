use super::schema_tests::FULL_SAMPLE;
use super::*;
use crate::color::Rgb;
use crate::setup::profile::derive_scheme;

fn find_issue<'a>(issues: &'a [SkinIssue], path: &str) -> &'a SkinIssue {
    issues
        .iter()
        .find(|found| found.path == path)
        .unwrap_or_else(|| panic!("no issue at {path}: {issues:?}"))
}

#[test]
fn defaults_reproduce_today() {
    let skin = builtin_skin();
    assert_eq!(skin.tab.working, "");
    assert_eq!(skin.tab.your_turn, "!");
    assert_eq!(skin.tab.approval, "! approve");
    assert_eq!(skin.tab.question, "! question");
    assert_eq!(skin.tab.error, "! error");
    assert_eq!(skin.tab.separator, "·");
    assert!(skin.tab.progress);
    assert_eq!(skin.glyphs.pointer, "▶");
    assert_eq!(skin.glyphs.bar, "▌");
    assert_eq!(skin.glyphs.spinner.concat(), "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏");
    assert_eq!(skin.glyphs.fill, "█");
    assert_eq!(skin.glyphs.empty, "░");
    assert!(skin.intro.enabled);
    assert_eq!(skin.intro.speed, 1.0);
    assert_eq!(skin.intro.find_text("prompt"), "press any key or click");
    assert_eq!(skin.intro.find_text("loading"), "syncing chats");
    assert_eq!(skin.intro.find_text("ready"), "{count} chats ready");
    assert_eq!(
        skin.intro.find_text("empty"),
        "no chats yet, type a folder next to start one"
    );
    assert!(skin.outro.enabled);
    assert_eq!(skin.outro.find_text("resuming"), "resuming");
    assert_eq!(skin.outro.find_text("new_chat"), "new chat in");
    assert_eq!(skin.terminal.background_opacity, 0.18);
    assert_eq!(skin.terminal.opacity, 90);
    assert!(skin.terminal.acrylic);
    assert_eq!(skin.terminal.font, "Cascadia Code");
    assert_eq!(skin.terminal.font_size, 11);
    assert_eq!(skin.terminal.icon, None);
    assert_eq!(skin.terminal.scheme, None);
}

#[test]
fn empty_file_gives_the_same_sections_as_the_builtin_skin() {
    let (empty, issues) = parse_skin("", None);
    let builtin = builtin_skin();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(empty.tab, builtin.tab);
    assert_eq!(empty.glyphs, builtin.glyphs);
    assert_eq!(empty.intro, builtin.intro);
    assert_eq!(empty.outro, builtin.outro);
    assert_eq!(empty.terminal, builtin.terminal);
}

#[test]
fn custom_sections_parse() {
    let (skin, issues) = parse_skin(FULL_SAMPLE, None);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(skin.tab.working, "~");
    assert_eq!(skin.tab.question, "? q");
    assert_eq!(skin.tab.separator, "-");
    assert!(!skin.tab.progress);
    assert_eq!(skin.glyphs.spinner, vec!["a", "b"]);
    assert_eq!(skin.glyphs.pointer, ">");
    assert_eq!(skin.glyphs.down, "v");
    assert_eq!(skin.intro.speed, 1.5);
    assert_eq!(skin.intro.find_text("ready"), "{count} ready");
    assert_eq!(skin.outro.find_text("new_chat"), "new");
    assert_eq!(skin.terminal.icon.as_deref(), Some("icon.png"));
    assert_eq!(skin.terminal.background_opacity, 0.2);
    assert_eq!(skin.terminal.opacity, 80);
    assert!(!skin.terminal.acrylic);
    assert_eq!(skin.terminal.font, "Consolas");
    assert_eq!(skin.terminal.font_size, 12);
    let scheme = skin.terminal.scheme.unwrap();
    assert_eq!(scheme.background, Rgb(0, 0, 1));
    assert_eq!(scheme.bright_white, Rgb(0, 0, 0x14));
}

#[test]
fn unknown_keys_in_new_sections_become_issues() {
    let text = "[tab]\nworkin = \"x\"\n[glyphs]\npointr = \"x\"\n[intro]\nspeeed = 1\n\
                [intro.texts]\nprompts = \"x\"\n[outro]\nenable = true\n[terminal]\nfonts = \"x\"\n\
                [terminal.scheme]\nredd = \"#000000\"\n";
    let (_, issues) = parse_skin(text, None);
    assert!(
        find_issue(&issues, "tab.workin")
            .message
            .contains("working")
    );
    assert!(
        find_issue(&issues, "glyphs.pointr")
            .message
            .contains("pointer")
    );
    find_issue(&issues, "intro.speeed");
    find_issue(&issues, "intro.texts.prompts");
    find_issue(&issues, "outro.enable");
    find_issue(&issues, "terminal.fonts");
    find_issue(&issues, "terminal.scheme.redd");
}

#[test]
fn wide_or_empty_glyphs_fall_back() {
    let text = "[glyphs]\npointer = \"🚀\"\nbar = \"\"\nspinner = [\"a\", \"🚀\", \"\"]\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.glyphs.pointer, "▶");
    assert_eq!(skin.glyphs.bar, "▌");
    assert_eq!(skin.glyphs.spinner, vec!["a", "⠙", "⠹"]);
    find_issue(&issues, "glyphs.pointer");
    find_issue(&issues, "glyphs.bar");
    find_issue(&issues, "glyphs.spinner[1]");
    find_issue(&issues, "glyphs.spinner[2]");
}

#[test]
fn out_of_range_values_are_clamped_with_issues() {
    let text = "[intro]\nspeed = 9.0\n[outro]\nspeed = 0.1\n[terminal]\nopacity = 150\n\
                font_size = 2\nbackground_opacity = 3.0\nfont = \"\"\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.intro.speed, 2.0);
    assert_eq!(skin.outro.speed, 0.5);
    assert_eq!(skin.terminal.opacity, 100);
    assert_eq!(skin.terminal.font_size, 6);
    assert_eq!(skin.terminal.background_opacity, 1.0);
    assert_eq!(skin.terminal.font, "Cascadia Code");
    find_issue(&issues, "intro.speed");
    find_issue(&issues, "terminal.opacity");
}

#[test]
fn partial_intro_texts_keep_the_other_defaults() {
    let (skin, issues) = parse_skin("[intro.texts]\nprompt = \"go\"\n", None);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(skin.intro.find_text("prompt"), "go");
    assert_eq!(skin.intro.find_text("loading"), "syncing chats");
}

#[test]
fn missing_scheme_colors_come_from_the_skin_colors() {
    let text = "[colors]\naccent = \"#010203\"\n\
                [terminal.scheme]\nred = \"#FF0000\"\nblue = \"sea\"\n";
    let (skin, issues) = parse_skin(text, None);
    let expected = TerminalScheme {
        red: Rgb(255, 0, 0),
        ..derive_scheme(&skin.colors)
    };
    assert_eq!(expected.cursor, Rgb(1, 2, 3));
    assert_eq!(skin.terminal.scheme, Some(expected));
    assert_eq!(issues.len(), 1, "{issues:?}");
    find_issue(&issues, "terminal.scheme.blue");
}

#[test]
fn a_long_title_line_is_cut() {
    let text = format!("[text]\ntitle = \"{}\\nSHORT\"\n", "A".repeat(60));
    let (skin, issues) = parse_skin(&text, None);
    assert_eq!(skin.text.title, format!("{}\nSHORT", "A".repeat(24)));
    find_issue(&issues, "text.title");
}

#[test]
fn motion_plays_only_when_animations_and_the_skin_allow_it() {
    let (skin, _) = parse_skin("[intro]\nenabled = false\n", None);
    assert!(!skin.intro.plays(true));
    assert!(builtin_skin().intro.plays(true));
    assert!(!builtin_skin().intro.plays(false));
}

#[test]
fn control_characters_are_removed_from_every_printed_text() {
    let text = "name = \"A\\u0007B\"\nauthor = \"x\\u001b[2J\"\n[text]\ntitle = \"ONE\\nTWO\\u0007\"\n\
                brand = \"b\\u001bb\"\ngreeting_night = \"hi\\u0007 {name}\"\n\
                [tab]\nworking = \"w\\u0007\"\nyour_turn = \"\\u001b]0;x\\u0007!\"\nseparator = \"\\u0007\"\n\
                [glyphs]\npointer = \"\\u0007\"\nspinner = [\"\\u001b\"]\n\
                [intro.texts]\nprompt = \"go\\u0007\"\n[outro.texts]\nresuming = \"r\\u001b\"\n\
                [terminal]\nfont = \"F\\u0007\"\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.name, "AB");
    assert_eq!(skin.author, "x[2J");
    assert_eq!(skin.text.title, "ONE\nTWO");
    assert_eq!(skin.text.brand, "bb");
    assert_eq!(skin.text.greeting_night, "hi {name}");
    assert_eq!(skin.tab.working, "w");
    assert_eq!(skin.tab.your_turn, "]0;x!");
    assert_eq!(skin.tab.separator, "·");
    assert_eq!(skin.glyphs.pointer, "▶");
    assert_eq!(skin.glyphs.spinner, vec!["⠋"]);
    assert_eq!(skin.intro.find_text("prompt"), "go");
    assert_eq!(skin.outro.find_text("resuming"), "r");
    assert_eq!(skin.terminal.font, "F");
    for path in [
        "name",
        "author",
        "text.title",
        "text.brand",
        "tab.working",
        "tab.separator",
        "glyphs.pointer",
        "glyphs.spinner[0]",
        "intro.texts.prompt",
        "outro.texts.resuming",
        "terminal.font",
    ] {
        find_issue(&issues, path);
    }
}

#[test]
fn not_a_number_and_infinity_fall_back_with_issues() {
    let text = "[scene]\nhorizon = nan\n[intro]\nspeed = nan\n[outro]\nspeed = inf\n\
                [terminal]\nbackground_opacity = -inf\n\
                [[layer]]\ntype = \"stars\"\ndensity = nan\n";
    let (skin, issues) = parse_skin(text, None);
    assert_eq!(skin.scene.horizon, 0.62);
    assert_eq!(skin.intro.speed, 1.0);
    assert_eq!(skin.outro.speed, 1.0);
    assert_eq!(skin.terminal.background_opacity, 0.18);
    for path in [
        "scene.horizon",
        "intro.speed",
        "outro.speed",
        "terminal.background_opacity",
        "layer[0].density",
    ] {
        assert!(
            find_issue(&issues, path)
                .message
                .contains("not a usable number")
        );
    }
}

#[test]
fn the_last_ui_marks_are_skinnable() {
    let skin = builtin_skin();
    assert_eq!(skin.glyphs.shade_light, "░");
    assert_eq!(skin.glyphs.shade_medium, "▒");
    assert_eq!(skin.glyphs.shade_dark, "▓");
    assert_eq!(skin.glyphs.switch_on, "●");
    assert_eq!(skin.glyphs.switch_off, "○");
    assert_eq!(skin.glyphs.switch_half, "◐");
    assert_eq!(skin.glyphs.success, "✓");
}

#[test]
fn star_and_folder_glyphs_are_skinnable() {
    let builtin = builtin_skin();
    assert_eq!(builtin.glyphs.star, "★");
    assert_eq!(builtin.glyphs.folder, "▤");
    let (skin, issues) = parse_skin("[glyphs]\nstar = \"♥\"\n", None);
    assert_eq!(skin.glyphs.star, "♥");
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn two_cell_star_is_an_issue_and_falls_back() {
    let (skin, issues) = parse_skin("[glyphs]\nstar = \"★★\"\n", None);
    assert_eq!(skin.glyphs.star, "★");
    find_issue(&issues, "glyphs.star");
}

#[test]
fn three_line_title_is_an_issue() {
    let (skin, issues) = parse_skin("[text]\ntitle = \"ONE\\nTWO\\nTHREE\"\n", None);
    assert_eq!(skin.text.title, "ONE\nTWO");
    find_issue(&issues, "text.title");
}

#[test]
fn empty_title_line_is_an_issue() {
    let (skin, issues) = parse_skin("[text]\ntitle = \"ONE\\n\\nTWO\"\n", None);
    assert_eq!(skin.text.title, "ONE\nTWO");
    find_issue(&issues, "text.title");
}

#[test]
fn builtin_title_is_claude_launcher() {
    assert_eq!(builtin_skin().text.title, "CLAUDE\nLAUNCHER");
}

#[test]
fn long_lists_are_cut_at_the_cap_with_an_issue() {
    let many = |count: usize, item: &str| vec![item; count].join(", ");
    let text = format!(
        "[glyphs]\nspinner = [{}]\n\n[colors]\nneon = [{}]\n\n[[layer]]\ntype = \"mountains\"\npeaks = [{}]\n",
        many(70, "\"a\""),
        many(70, "\"#112233\""),
        many(70, "[0.5, 0.5]"),
    );
    let (skin, issues) = parse_skin(&text, None);
    assert_eq!(skin.glyphs.spinner.len(), MAX_LIST_ITEMS);
    assert_eq!(skin.colors.neon.len(), MAX_LIST_ITEMS);
    let Some(crate::skin::Layer::Mountains { peaks, .. }) = skin.layers.first() else {
        panic!("no mountains layer");
    };
    assert_eq!(peaks.len(), MAX_LIST_ITEMS);
    find_issue(&issues, "glyphs.spinner");
    find_issue(&issues, "colors.neon");
    find_issue(&issues, "layer[0].peaks");
}

#[test]
fn lists_at_the_cap_raise_no_issue() {
    let text = format!(
        "[glyphs]\nspinner = [{}]\n",
        vec!["\"a\""; MAX_LIST_ITEMS].join(", ")
    );
    let (skin, issues) = parse_skin(&text, None);
    assert_eq!(skin.glyphs.spinner.len(), MAX_LIST_ITEMS);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn bad_notification_values_fall_back_and_are_reported() {
    let text = "[notifications]\ncorners = [\"a\"]\ntop = [\"ab\"]\ntext = \"blue\"\ncolour = 1\n";
    let (skin, issues) = parse_skin(text, None);
    let look = &skin.colors.notifications;
    assert!(look.corners.is_empty());
    assert_eq!(look.top, ["━"]);
    assert_eq!(look.text, None);
    let paths: Vec<&str> = issues.iter().map(|issue| issue.path.as_str()).collect();
    for path in ["corners", "top", "text", "colour"] {
        let full = format!("notifications.{path}");
        assert!(paths.contains(&full.as_str()), "{path} {paths:?}");
    }
}

#[test]
fn a_notification_picture_that_is_missing_or_too_big_is_skipped() {
    let text = "[notifications]\npicture = \"pop.png\"\n";
    let load = |images: &str| {
        let package = format!("{text}{images}");
        super::load_skin_package_bytes(package.as_bytes()).unwrap()
    };
    let (skin, issues) = load("");
    assert_eq!(skin.colors.notifications.sprite, None);
    assert_eq!(issues[0].path, "notifications.picture");
    let big = super::encode_base64(super::BUILTIN_LOGO_PNG);
    let (skin, issues) = load(&format!("[images]\n\"pop.png\" = \"{big}\"\n"));
    assert_eq!(skin.colors.notifications.sprite, None);
    assert!(issues[0].message.contains("at most 16x12"), "{issues:?}");
}
