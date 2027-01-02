use std::collections::BTreeMap;

use serde::Deserialize;
use toml::{Table, Value};

use super::model::{Colors, Texts};
use super::sections_model::{
    Companion, Glyphs, IntroColors, Motion, TabMarks, TerminalLook, TerminalScheme,
};
use super::{SkinIssue, cap_list, fix_number, issue, join_path, read_section, report_unknown_keys};
use crate::color::Rgb;
use crate::setup::profile::derive_scheme;
use crate::text;

const LINE_MAX: usize = 60;

pub(super) const COMPANION_KEYS: &[&str] =
    &["name", "awake", "asleep", "happy", "working", "needs_you"];
pub(super) const TAB_KEYS: &[&str] = &[
    "working",
    "your_turn",
    "approval",
    "question",
    "error",
    "separator",
    "progress",
];

pub(super) const GLYPH_KEYS: &[&str] = &[
    "spinner",
    "pointer",
    "bar",
    "scrollbar",
    "prompt",
    "detail",
    "marker",
    "separator",
    "ok",
    "fail",
    "error",
    "rule",
    "fill",
    "empty",
    "next",
    "shade_light",
    "shade_medium",
    "shade_dark",
    "switch_on",
    "switch_off",
    "switch_half",
    "success",
    "up",
    "down",
    "star",
    "folder",
    "attention",
];

pub(super) const MOTION_KEYS: &[&str] = &["enabled", "speed", "texts"];
pub(super) const INTRO_KEYS: &[&str] = &["enabled", "speed", "texts", "colors"];
pub(super) const INTRO_COLOR_KEYS: &[&str] = &["status", "greeting", "prompt"];
pub(super) const INTRO_TEXT_KEYS: &[&str] = &["prompt", "loading", "ready", "empty"];
pub(super) const OUTRO_TEXT_KEYS: &[&str] = &["resuming", "new_chat"];

pub(super) const TERMINAL_KEYS: &[&str] = &[
    "icon",
    "background",
    "background_opacity",
    "opacity",
    "acrylic",
    "font",
    "font_size",
    "scheme",
];

pub(super) const SCHEME_KEYS: &[&str] = &[
    "background",
    "foreground",
    "cursor",
    "selection",
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "purple",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_purple",
    "bright_cyan",
    "bright_white",
];

#[derive(Deserialize)]
#[serde(default)]
struct RawMotion {
    enabled: bool,
    speed: f32,
    texts: BTreeMap<String, String>,
}

impl Default for RawMotion {
    fn default() -> RawMotion {
        RawMotion {
            enabled: true,
            speed: 1.0,
            texts: BTreeMap::new(),
        }
    }
}

pub(super) fn strip_controls(
    value: &mut String,
    keeps_newline: bool,
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    let is_allowed = |glyph: char| !glyph.is_control() || (keeps_newline && glyph == '\n');
    if value.chars().all(is_allowed) {
        return;
    }
    issues.push(issue(
        path,
        "control characters are not allowed, they were removed".to_string(),
    ));
    *value = value.chars().filter(|glyph| is_allowed(*glyph)).collect();
}

fn fix_text(value: &mut String, max: usize, path: &str, issues: &mut Vec<SkinIssue>) {
    strip_controls(value, false, path, issues);
    if value.chars().count() <= max {
        return;
    }
    issues.push(issue(
        path,
        format!("longer than {max} characters, the end is cut off"),
    ));
    *value = value.chars().take(max).collect();
}

pub(super) fn fix_glyph(
    value: &mut String,
    default: &str,
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    let has_control = value.chars().any(char::is_control);
    let is_one_cell = !has_control && value.chars().count() == 1 && text::width(value) == 1;
    if is_one_cell {
        return;
    }
    issues.push(issue(
        path,
        format!("needs exactly one character that fills one cell, using `{default}`"),
    ));
    *value = default.to_string();
}

fn fix_whole(
    value: &mut u8,
    default: u8,
    range: (u8, u8),
    path: &str,
    issues: &mut Vec<SkinIssue>,
) {
    let clamped = (*value).clamp(range.0, range.1);
    if clamped == *value {
        return;
    }
    issues.push(issue(
        path,
        format!(
            "{value} is out of range, using {clamped} (allowed {} to {}, usual {default})",
            range.0, range.1
        ),
    ));
    *value = clamped;
}

fn fix_file_name(value: &mut Option<String>) {
    if value.as_deref() == Some("") {
        *value = None;
    }
}

const TITLE_LINES_MAX: usize = 2;

fn tidy_title_lines(title: &mut String, issues: &mut Vec<SkinIssue>) {
    if title.is_empty() {
        return;
    }
    let all: Vec<&str> = title.split('\n').collect();
    let filled: Vec<&str> = all
        .iter()
        .copied()
        .filter(|line| !line.is_empty())
        .collect();
    if filled.len() < all.len() {
        issues.push(issue(
            "text.title",
            "empty lines are not allowed, they were removed".to_string(),
        ));
    }
    if filled.len() > TITLE_LINES_MAX {
        issues.push(issue(
            "text.title",
            format!("more than {TITLE_LINES_MAX} lines, the extra lines are cut off"),
        ));
    }
    let mut kept: Vec<String> = filled
        .into_iter()
        .take(TITLE_LINES_MAX)
        .map(str::to_string)
        .collect();
    for line in &mut kept {
        fix_text(line, 24, "text.title", issues);
    }
    *title = kept.join("\n");
}

pub(super) fn tidy_texts(mut texts: Texts, issues: &mut Vec<SkinIssue>) -> Texts {
    strip_controls(&mut texts.title, true, "text.title", issues);
    tidy_title_lines(&mut texts.title, issues);
    let singles = [
        ("text.brand", &mut texts.brand),
        ("text.greeting_morning", &mut texts.greeting_morning),
        ("text.greeting_afternoon", &mut texts.greeting_afternoon),
        ("text.greeting_evening", &mut texts.greeting_evening),
        ("text.greeting_night", &mut texts.greeting_night),
    ];
    for (path, value) in singles {
        strip_controls(value, false, path, issues);
    }
    texts
}

pub(super) fn read_tab(table: &Table, issues: &mut Vec<SkinIssue>) -> TabMarks {
    let mut marks: TabMarks = read_section(table, "tab", TAB_KEYS, issues);
    let defaults = TabMarks::default();
    let labels = [
        ("tab.working", &mut marks.working),
        ("tab.your_turn", &mut marks.your_turn),
        ("tab.approval", &mut marks.approval),
        ("tab.question", &mut marks.question),
        ("tab.error", &mut marks.error),
    ];
    for (path, mark) in labels {
        fix_text(mark, 24, path, issues);
    }
    fix_glyph(
        &mut marks.separator,
        &defaults.separator,
        "tab.separator",
        issues,
    );
    marks
}

pub(super) fn read_companion(table: &Table, issues: &mut Vec<SkinIssue>) -> Companion {
    let mut companion: Companion = read_section(table, "companion", COMPANION_KEYS, issues);
    fix_text(&mut companion.name, 16, "companion.name", issues);
    let singles = [
        ("companion.awake", &mut companion.awake),
        ("companion.asleep", &mut companion.asleep),
        ("companion.happy", &mut companion.happy),
    ];
    for (path, face) in singles {
        fix_text(face, 12, path, issues);
    }
    let lists = [
        ("companion.working", &mut companion.working),
        ("companion.needs_you", &mut companion.needs_you),
    ];
    for (path, faces) in lists {
        faces.truncate(8);
        for face in faces {
            fix_text(face, 12, path, issues);
        }
    }
    companion
}

pub(super) fn read_glyphs(table: &Table, issues: &mut Vec<SkinIssue>) -> Glyphs {
    let mut glyphs: Glyphs = read_section(table, "glyphs", GLYPH_KEYS, issues);
    let defaults = Glyphs::default();
    let slots = [
        ("pointer", &mut glyphs.pointer, &defaults.pointer),
        ("bar", &mut glyphs.bar, &defaults.bar),
        ("scrollbar", &mut glyphs.scrollbar, &defaults.scrollbar),
        ("prompt", &mut glyphs.prompt, &defaults.prompt),
        ("detail", &mut glyphs.detail, &defaults.detail),
        ("marker", &mut glyphs.marker, &defaults.marker),
        ("separator", &mut glyphs.separator, &defaults.separator),
        ("ok", &mut glyphs.ok, &defaults.ok),
        ("fail", &mut glyphs.fail, &defaults.fail),
        ("error", &mut glyphs.error, &defaults.error),
        ("rule", &mut glyphs.rule, &defaults.rule),
        ("fill", &mut glyphs.fill, &defaults.fill),
        ("empty", &mut glyphs.empty, &defaults.empty),
        ("next", &mut glyphs.next, &defaults.next),
        (
            "shade_light",
            &mut glyphs.shade_light,
            &defaults.shade_light,
        ),
        (
            "shade_medium",
            &mut glyphs.shade_medium,
            &defaults.shade_medium,
        ),
        ("shade_dark", &mut glyphs.shade_dark, &defaults.shade_dark),
        ("switch_on", &mut glyphs.switch_on, &defaults.switch_on),
        ("switch_off", &mut glyphs.switch_off, &defaults.switch_off),
        (
            "switch_half",
            &mut glyphs.switch_half,
            &defaults.switch_half,
        ),
        ("success", &mut glyphs.success, &defaults.success),
        ("up", &mut glyphs.up, &defaults.up),
        ("down", &mut glyphs.down, &defaults.down),
        ("star", &mut glyphs.star, &defaults.star),
        ("folder", &mut glyphs.folder, &defaults.folder),
        ("attention", &mut glyphs.attention, &defaults.attention),
    ];
    for (name, glyph, default) in slots {
        fix_glyph(glyph, default, &join_path("glyphs", name), issues);
    }
    tidy_spinner(&mut glyphs.spinner, &defaults.spinner, issues);
    glyphs
}

fn tidy_spinner(frames: &mut Vec<String>, default: &[String], issues: &mut Vec<SkinIssue>) {
    if frames.is_empty() {
        issues.push(issue(
            "glyphs.spinner",
            "needs at least one frame, using the default".to_string(),
        ));
        *frames = default.to_vec();
        return;
    }
    cap_list(frames, "glyphs.spinner", issues);
    for (index, frame) in frames.iter_mut().enumerate() {
        let path = format!("glyphs.spinner[{index}]");
        fix_glyph(frame, &default[index % default.len()], &path, issues);
    }
}

pub(super) fn read_motion(
    table: &Table,
    key: &str,
    mut base: Motion,
    known: &[&str],
    text_keys: &[&str],
    issues: &mut Vec<SkinIssue>,
) -> Motion {
    let raw: RawMotion = read_section(table, key, known, issues);
    let texts_path = join_path(key, "texts");
    if let Some(texts) = table
        .get(key)
        .and_then(|section| section.get("texts"))
        .and_then(|texts| texts.as_table())
    {
        report_unknown_keys(texts, &texts_path, text_keys, issues);
    }
    for (name, mut text_value) in raw.texts {
        if !text_keys.contains(&name.as_str()) {
            continue;
        }
        fix_text(
            &mut text_value,
            LINE_MAX,
            &join_path(&texts_path, &name),
            issues,
        );
        base.texts.insert(name, text_value);
    }
    base.enabled = raw.enabled;
    base.speed = raw.speed;
    fix_number(
        &mut base.speed,
        1.0,
        (0.5, 2.0),
        &join_path(key, "speed"),
        issues,
    );
    base
}

fn read_color_list(
    section: &Table,
    key: &str,
    limits: (usize, usize),
    target: &mut Vec<Rgb>,
    issues: &mut Vec<SkinIssue>,
) {
    let Some(value) = section.get(key) else {
        return;
    };
    let path = join_path("intro.colors", key);
    let list = match Value::clone(value).try_into::<Vec<Rgb>>() {
        Ok(list) => list,
        Err(error) => {
            issues.push(issue(&path, error.message().to_string()));
            return;
        }
    };
    if !(limits.0..=limits.1).contains(&list.len()) {
        let message = format!(
            "needs {} to {} colors, using the default",
            limits.0, limits.1
        );
        issues.push(issue(&path, message));
        return;
    }
    *target = list;
}

pub(super) fn read_intro_colors(table: &Table, issues: &mut Vec<SkinIssue>) -> IntroColors {
    let mut colors = IntroColors::default();
    let Some(value) = table.get("intro").and_then(|intro| intro.get("colors")) else {
        return colors;
    };
    let Some(section) = value.as_table() else {
        issues.push(issue(
            "intro.colors",
            "expected an [intro.colors] section".to_string(),
        ));
        return colors;
    };
    report_unknown_keys(section, "intro.colors", INTRO_COLOR_KEYS, issues);
    read_color_list(section, "status", (2, 2), &mut colors.status, issues);
    read_color_list(section, "greeting", (2, 4), &mut colors.greeting, issues);
    read_color_list(section, "prompt", (2, 2), &mut colors.prompt, issues);
    colors
}

fn read_scheme(
    given: &Value,
    colors: &Colors,
    issues: &mut Vec<SkinIssue>,
) -> Option<TerminalScheme> {
    let path = "terminal.scheme";
    let Some(given) = given.as_table() else {
        issues.push(issue(
            path,
            "expected a [terminal.scheme] table".to_string(),
        ));
        return None;
    };
    report_unknown_keys(given, path, SCHEME_KEYS, issues);
    let mut scheme = Table::try_from(derive_scheme(colors)).ok()?;
    for (name, color) in given {
        match color.clone().try_into::<Rgb>() {
            Ok(_) => {
                scheme.insert(name.clone(), color.clone());
            }
            Err(error) => issues.push(issue(&join_path(path, name), error.message().to_string())),
        }
    }
    scheme.try_into().ok()
}

pub(super) fn read_terminal(
    table: &Table,
    colors: &Colors,
    issues: &mut Vec<SkinIssue>,
) -> TerminalLook {
    let mut look: TerminalLook = read_section(table, "terminal", TERMINAL_KEYS, issues);
    look.scheme = table
        .get("terminal")
        .and_then(|section| section.get("scheme"))
        .and_then(|scheme| read_scheme(scheme, colors, issues));
    let defaults = TerminalLook::default();
    fix_file_name(&mut look.icon);
    fix_file_name(&mut look.background);
    fix_number(
        &mut look.background_opacity,
        defaults.background_opacity,
        (0.0, 1.0),
        "terminal.background_opacity",
        issues,
    );
    fix_whole(
        &mut look.opacity,
        defaults.opacity,
        (0, 100),
        "terminal.opacity",
        issues,
    );
    fix_whole(
        &mut look.font_size,
        defaults.font_size,
        (6, 32),
        "terminal.font_size",
        issues,
    );
    fix_text(&mut look.font, LINE_MAX, "terminal.font", issues);
    if look.font.trim().is_empty() {
        look.font = defaults.font;
    }
    look
}
