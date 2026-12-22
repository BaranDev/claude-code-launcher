use super::*;
use crate::skin::builtin_skin;
use crate::term::ColorMode;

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

fn sample_chat() -> Chat {
    let prompts = [
        "ok",
        "/clear",
        "we want no new dependency",
        "find the needle in this prompt",
        "oldest of the shown five",
        "never shown",
    ];
    Chat {
        id: "38006674-aaaa-bbbb".to_string(),
        dir: "D:\\git clones\\ozbul projects\\vee".to_string(),
        leaf: "vee".to_string(),
        ts_ms: 1_765_986_060_000,
        title: "VEE Frontend Chat".to_string(),
        branch: None,
        model: Some("Opus 5.5".to_string()),
        size: 1_503_238_553,
        count: 2929,
        prompts: prompts.iter().map(|p| p.to_string()).collect(),
        prompts_lower: prompts.iter().map(|p| text::fold_case(p)).collect(),
        transcript: std::path::PathBuf::new(),
        ..Chat::default()
    }
}

fn lines_for(via: Via, words: &[String], width: usize, painter: &Painter) -> Vec<String> {
    let chat = sample_chat();
    let now = chat.ts_ms + 30_000;
    details_lines(&chat, &via, words, width, &builtin_skin(), painter, now)
}

#[test]
fn details_show_matched_prompt() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let words = vec!["needle".to_string()];
    let lines = lines_for(Via::Prompt(3), &words, 60, &painter);
    let texts: Vec<String> = lines.iter().map(|line| visible_text(line)).collect();
    let heading = texts
        .iter()
        .position(|line| line.contains("MATCHED PROMPT"))
        .expect("matched prompt heading");
    let title = texts
        .iter()
        .position(|line| line.contains("VEE Frontend Chat"))
        .expect("title");
    assert!(heading < title);
    assert!(
        texts
            .iter()
            .any(|line| line.contains(&sample_chat().prompts[3]))
    );
    let accent = painter.fg(builtin_skin().colors.accent);
    assert!(
        lines
            .iter()
            .any(|line| line.contains(&format!("{accent}{BOLD}needle")))
    );
}

#[test]
fn skin_shades_and_marks_reach_the_details_pane() {
    let skin = crate::skin::parse_skin(
        "[glyphs]\nshade_light = \"1\"\nshade_medium = \"2\"\nshade_dark = \"3\"\n\
             detail = \"*\"\nseparator = \"|\"\n",
        None,
    )
    .0;
    let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
    let text = lines_for(Via::Name, &[], 60, &painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("123 RECENT PROMPTS"));
    assert!(text.contains("* active   just now  |  "));
}

#[test]
fn name_hits_show_no_matched_prompt() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let texts: Vec<String> = lines_for(Via::Name, &[], 60, &painter)
        .iter()
        .map(|line| visible_text(line))
        .collect();
    assert!(!texts.iter().any(|line| line.contains("MATCHED PROMPT")));
    assert!(texts[1].contains("VEE Frontend Chat"));
}

#[test]
fn shows_facts_and_five_recent_prompts() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let text = lines_for(Via::Name, &[], 60, &painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("◢ folder   D:\\git clones\\ozbul projects\\vee"));
    assert!(text.contains("◢ branch   none"));
    assert!(text.contains("◢ model    Opus 5.5"));
    assert!(text.contains("◢ active   just now  ·  "));
    assert!(text.contains("◢ prompts  2929  ·  1.4 GB"));
    assert!(text.contains("◢ session  38006674"));
    assert!(text.contains("░▒▓ RECENT PROMPTS"));
    assert!(text.contains("› oldest of the shown five"));
    assert!(!text.contains("never shown"));
}

#[test]
fn folder_last_use_reads_just_now_and_minutes_ago() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let row = FolderRow {
        dir: "D:\\demo".to_string(),
        chats: 2,
        last_ms: Some(1_000_000),
    };
    let skin = builtin_skin();
    let render = |now_ms: i64| {
        folder_details_lines(&row, &[], 60, &skin, &painter, now_ms)
            .iter()
            .map(|line| visible_text(line))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(render(1_030_000).contains("just now  \u{b7}  "));
    assert!(!render(1_030_000).contains("now ago"));
    assert!(render(1_000_000 + 5 * 60_000).contains("5m ago  \u{b7}  "));
}

#[test]
fn far_match_is_shown_as_an_excerpt() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let mut chat = sample_chat();
    let long = format!("{} the needle is here", "filler words ".repeat(40));
    chat.prompts[3] = long.clone();
    chat.prompts_lower[3] = text::fold_case(&long);
    let words = vec!["needle".to_string()];
    let lines = details_lines(
        &chat,
        &Via::Prompt(3),
        &words,
        40,
        &builtin_skin(),
        &painter,
        0,
    );
    let text = lines
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("needle"));
}

#[test]
fn every_width_fits() {
    let words = vec!["needle".to_string(), "日本".to_string()];
    for painter in [
        Painter::new(ColorMode::TrueColor, true),
        Painter::new(ColorMode::Palette16, false),
    ] {
        for width in 0..=120 {
            for via in [Via::Name, Via::Prompt(3), Via::Prompt(99)] {
                for line in lines_for(via, &words, width, &painter) {
                    assert_eq!(text::width(&visible_text(&line)), width, "{width}");
                }
            }
        }
    }
}

#[test]
fn the_pane_says_when_a_chat_gets_auto_deleted_or_is_gone() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let show = |chat: &Chat| {
        details_lines(
            chat,
            &Via::Name,
            &[],
            60,
            &builtin_skin(),
            &painter,
            chat.ts_ms,
        )
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
    };
    let mut expiring = sample_chat();
    expiring.days_left = Some(1);
    assert!(show(&expiring).contains("Gets auto-deleted in 1 day"));
    let mut trashed = sample_chat();
    trashed.is_in_trash = true;
    assert!(show(&trashed).contains("Enter brings it back"));
    let mut gone = sample_chat();
    gone.is_gone = true;
    assert!(show(&gone).contains("file is gone"));
    assert!(!show(&sample_chat()).contains("gone"));
}
