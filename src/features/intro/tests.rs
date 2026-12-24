use super::*;
use crate::color::Rgb;
use crate::skin::{builtin_skin, parse_skin};
use crate::term::{ColorMode, Painter, detect_caps};

fn visible_text(line: &str) -> String {
    let mut text = String::new();
    let mut in_escape = false;
    for glyph in line.chars() {
        match (in_escape, glyph) {
            (true, 'm') => in_escape = false,
            (true, _) => {}
            (false, '\x1b') => in_escape = true,
            (false, _) => text.push(glyph),
        }
    }
    text
}

fn frame_text(w: usize, t: f32, u: f32) -> String {
    frame_text_for(&builtin_skin(), w, t, u)
}

fn frame_text_for(skin: &Skin, w: usize, t: f32, u: f32) -> String {
    let scene = Scene::new(skin, w, 29);
    let canvas = intro_frame(
        &scene,
        skin,
        &ImageSet::default(),
        t,
        u,
        "good morning, Baran",
        "syncing chats",
        w,
    );
    let painter = Painter::new(ColorMode::TrueColor, true);
    canvas
        .to_lines(&painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn brightness(u: f32) -> u64 {
    let skin = builtin_skin();
    let scene = Scene::new(&skin, 120, 29);
    let canvas = intro_frame(&scene, &skin, &ImageSet::default(), 3.0, u, "hi", "ok", 120);
    let mut total = 0;
    for y in 0..canvas.h {
        for x in 0..canvas.w {
            let Rgb(r, g, b) = canvas.get(x, y);
            total += u64::from(r) + u64::from(g) + u64::from(b);
        }
    }
    total
}

fn caps_with(pairs: &'static [(&'static str, &'static str)]) -> crate::term::Caps {
    let env = move |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    };
    detect_caps(&env, true, false)
}

#[test]
fn greeting_by_hour() {
    let t = builtin_skin().text;
    assert_eq!(greeting(&t, "Baran", 9), "good morning, Baran");
    assert_eq!(greeting(&t, "Baran", 13), "good afternoon, Baran");
    assert_eq!(greeting(&t, "Baran", 18), "good evening, Baran");
    assert_eq!(greeting(&t, "Baran", 2), "late night, Baran. let's cook");
}

#[test]
fn greeting_hour_edges() {
    let t = builtin_skin().text;
    assert_eq!(greeting(&t, "B", 5), "good morning, B");
    assert_eq!(greeting(&t, "B", 12), "good afternoon, B");
    assert_eq!(greeting(&t, "B", 17), "good evening, B");
    assert_eq!(greeting(&t, "B", 22), "late night, B. let's cook");
    assert_eq!(greeting(&t, "B", 4), "late night, B. let's cook");
}

#[test]
fn prompt_appears_after_1_8_s() {
    assert!(!frame_text(120, 1.7, 0.0).contains("press any key"));
    assert!(frame_text(120, 2.0, 0.0).contains("press any key or click  ▸"));
}

#[test]
fn prompt_hides_while_closing() {
    assert!(!frame_text(120, 3.0, 0.3).contains("press any key"));
}

#[test]
fn brand_shown_only_when_wide() {
    let mut skin = builtin_skin();
    skin.text.brand = "Signed".to_string();
    assert!(!frame_text_for(&skin, 109, 1.5, 0.0).contains("Signed"));
    assert!(frame_text_for(&skin, 110, 1.5, 0.0).contains("Signed"));
    assert!(!frame_text_for(&skin, 110, 1.3, 0.0).contains("Signed"));
}

#[test]
fn builtin_intro_has_no_brand() {
    assert!(builtin_skin().text.brand.is_empty());
}

#[test]
fn typed_greeting_grows_with_time() {
    let early = frame_text(120, 1.2, 0.0);
    assert!(early.contains("good m"));
    assert!(!early.contains("good morning"));
    assert!(frame_text(120, 2.5, 0.0).contains("good morning, Baran"));
}

#[test]
fn closing_fades_to_dark() {
    assert!(brightness(0.99) < brightness(0.0));
}

#[test]
fn status_line_is_centered_text() {
    assert!(frame_text(120, 2.0, 0.0).contains("syncing chats"));
}

fn skin_from(text: &str) -> Skin {
    parse_skin(text, None).0
}

#[test]
fn speed_scales_frame_time() {
    assert_eq!(frame_budget(1.0, 1.0), Duration::from_secs_f32(1.0 / 30.0));
    assert_eq!(frame_budget(1.0, 2.0), Duration::from_secs_f32(1.0 / 60.0));
    assert_eq!(frame_budget(1.0, 9.0), frame_budget(1.0, 2.0));
    assert_eq!(frame_budget(1.0, 0.1), Duration::from_secs_f32(1.0 / 15.0));
    assert_eq!(
        frame_budget(100.0, 2.0),
        Duration::from_secs_f32(1.0 / 24.0)
    );
}

#[test]
fn skin_texts_and_glyphs_reach_the_prompt_line() {
    let skin = skin_from("[glyphs]\nnext = \"»\"\n[intro.texts]\nprompt = \"go on\"\n");
    assert!(frame_text_for(&skin, 120, 2.0, 0.0).contains("go on  »"));
}

#[test]
fn status_line_uses_skin_texts_and_marker() {
    let skin = builtin_skin();
    assert_eq!(
        describe_status(&skin, false, 3, 0.0, true, (0, 0)),
        "◆ 3 chats ready"
    );
    assert_eq!(
        describe_status(&skin, false, 0, 0.0, true, (0, 0)),
        "◆ no chats yet, type a folder next to start one"
    );
    assert_eq!(
        describe_status(&skin, true, 0, 0.0, true, (0, 0)),
        "⠋ syncing chats"
    );
    assert_eq!(
        describe_status(&skin, true, 0, 0.0, false, (0, 0)),
        "| syncing chats"
    );
    let custom = skin_from(
        "[glyphs]\nmarker = \"*\"\nspinner = [\"a\", \"b\"]\n[intro.texts]\n\
         ready = \"{count} here\"\nloading = \"wait\"\n",
    );
    assert_eq!(
        describe_status(&custom, false, 7, 0.0, true, (0, 0)),
        "* 7 here"
    );
    assert_eq!(
        describe_status(&custom, true, 0, 0.0, true, (0, 0)),
        "a wait"
    );
}

#[test]
fn loading_status_shows_index_progress_once_a_total_is_known() {
    let skin = builtin_skin();
    assert_eq!(
        describe_status(&skin, true, 0, 0.0, true, (840, 2310)),
        "⠋ indexing 840 / 2,310 chats"
    );
}

#[test]
fn intro_support() {
    assert_eq!(
        Intro.support(&caps_with(&[]), (59, 30)),
        Support::Unavailable("terminal smaller than 60x18".to_string())
    );
    assert_eq!(
        Intro.support(&caps_with(&[]), (120, 17)),
        Support::Unavailable("terminal smaller than 60x18".to_string())
    );
    assert_eq!(Intro.support(&caps_with(&[]), (120, 30)), Support::Full);
    assert_eq!(
        Intro.support(&caps_with(&[("CLAUDE_LAUNCHER_COLORS", "16")]), (120, 30)),
        Support::Fallback("16 colors, gradients are banded".to_string())
    );
    assert_eq!(Intro.name(), "Intro animation");
}

#[test]
fn system_time_zone_is_available() {
    assert!(jiff::tz::TimeZone::try_system().is_ok());
}

fn sample_chat() -> Chat {
    Chat {
        id: "id".to_string(),
        dir: "dir".to_string(),
        leaf: "leaf".to_string(),
        ts_ms: 0,
        title: "title".to_string(),
        branch: None,
        model: None,
        size: 0,
        count: 0,
        prompts: Vec::new(),
        prompts_lower: Vec::new(),
        transcript: std::path::PathBuf::new(),
        ..Chat::default()
    }
}

#[test]
fn loading_reports_loaded_chats() {
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(vec![sample_chat()]).unwrap();
    let mut loading = Loading::new();
    loading.poll(&receiver);
    assert!(matches!(loading.into_chat_load(), ChatLoad::Loaded(chats) if chats.len() == 1));
}

#[test]
fn loading_stays_pending_while_the_sender_lives() {
    let (_sender, receiver) = std::sync::mpsc::channel::<Vec<Chat>>();
    let mut loading = Loading::new();
    loading.poll(&receiver);
    assert!(matches!(loading.into_chat_load(), ChatLoad::Pending));
}

#[test]
fn loading_reports_a_lost_loader() {
    let (sender, receiver) = std::sync::mpsc::channel::<Vec<Chat>>();
    drop(sender);
    let mut loading = Loading::new();
    loading.poll(&receiver);
    assert!(matches!(loading.into_chat_load(), ChatLoad::Lost));
}

fn fingerprint_frame(skin: &Skin, t: f32) -> u64 {
    let scene = Scene::new(skin, 120, 29);
    let canvas = intro_frame(
        &scene,
        skin,
        &ImageSet::default(),
        t,
        0.0,
        "good morning, Baran",
        "3 chats ready",
        120,
    );
    let painter = Painter::new(ColorMode::TrueColor, true);
    canvas
        .to_lines(&painter)
        .join("\n")
        .bytes()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn synthwave_intro_frame_unchanged() {
    let skin = builtin_skin();
    assert_eq!(fingerprint_frame(&skin, 3.4), 5727902411014132310);
    assert_eq!(fingerprint_frame(&skin, 6.1), 7699954730290966367);
}
