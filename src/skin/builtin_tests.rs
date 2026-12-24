use std::fs;
use std::path::Path;

use super::{
    Skin, TerminalLook, list_builtin_skins, list_skins, load_skin, load_skin_package_bytes,
};
use crate::text;

fn load_each_builtin() -> Vec<(&'static str, Skin)> {
    list_builtin_skins()
        .iter()
        .map(|(name, bytes)| {
            let (skin, issues) = load_skin_package_bytes(bytes).unwrap();
            assert!(issues.is_empty(), "{name}: {issues:?}");
            (*name, skin)
        })
        .collect()
}

fn write_folder_skin(launcher: &Path, name: &str, text: &str) {
    let folder = launcher.join("skins").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), text).unwrap();
}

#[test]
fn all_builtins_load_without_issues() {
    let skins = load_each_builtin();
    let names: Vec<&str> = skins.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "synthwave",
            "bubblegum",
            "bubblegum-dark",
            "voyage",
            "medieval"
        ]
    );
    for (name, skin) in &skins {
        assert!(!skin.layers.is_empty(), "{name} has no layers");
    }
    let voyage = &skins[3].1;
    assert_ne!(voyage.terminal, TerminalLook::default());
    assert!(voyage.terminal.scheme.is_some());
    let icon = voyage.terminal.icon.as_ref().unwrap();
    let background = voyage.terminal.background.as_ref().unwrap();
    assert!(voyage.images.contains_key(icon));
    assert!(voyage.images.contains_key(background));
}

#[test]
fn builtin_packages_reach_the_loader_by_name() {
    let launcher = tempfile::tempdir().unwrap();
    for name in ["bubblegum", "bubblegum-dark", "voyage", "medieval"] {
        let (skin, issues) = load_skin(name, launcher.path());
        assert!(issues.is_empty(), "{name}: {issues:?}");
        assert!(skin.is_package(), "{name}");
    }
}

#[test]
fn user_skin_overrides_builtin_name() {
    let launcher = tempfile::tempdir().unwrap();
    write_folder_skin(launcher.path(), "voyage", "name = \"Mine\"");
    let (skin, issues) = load_skin("voyage", launcher.path());
    assert_eq!(skin.name, "Mine");
    assert!(issues.is_empty());
    let entries = list_skins(launcher.path());
    let voyage = entries.iter().find(|entry| entry.name == "voyage").unwrap();
    assert!(!voyage.builtin);
    assert!(voyage.overrides_builtin());
}

#[test]
fn builtins_listed_once() {
    let launcher = tempfile::tempdir().unwrap();
    write_folder_skin(launcher.path(), "bubblegum", "name = \"Mine\"");
    write_folder_skin(launcher.path(), "zeta", "name = \"Zeta\"");
    let entries = list_skins(launcher.path());
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "synthwave",
            "bubblegum",
            "bubblegum-dark",
            "voyage",
            "medieval",
            "zeta"
        ]
    );
    let flags: Vec<bool> = entries.iter().map(|entry| entry.builtin).collect();
    assert_eq!(flags, [true, false, true, true, true, false]);
}

#[test]
fn builtins_are_listed_with_their_authors() {
    let launcher = tempfile::tempdir().unwrap();
    for entry in list_skins(launcher.path()) {
        assert!(entry.builtin, "{}", entry.name);
        assert!(!entry.author.is_empty(), "{}", entry.name);
        assert!(entry.issues.is_empty(), "{}", entry.name);
    }
}

#[test]
fn builtin_glyphs_are_one_cell() {
    for (name, skin) in load_each_builtin() {
        let glyphs = &skin.glyphs;
        let singles = [
            &glyphs.pointer,
            &glyphs.bar,
            &glyphs.scrollbar,
            &glyphs.prompt,
            &glyphs.detail,
            &glyphs.marker,
            &glyphs.separator,
            &glyphs.ok,
            &glyphs.fail,
            &glyphs.error,
            &glyphs.rule,
            &glyphs.fill,
            &glyphs.empty,
            &glyphs.next,
            &glyphs.success,
            &skin.tab.separator,
        ];
        for glyph in singles.into_iter().chain(&glyphs.spinner) {
            assert_eq!(text::width(glyph), 1, "{name}: `{glyph}`");
        }
    }
}

#[test]
fn builtin_tab_marks_are_one_cell() {
    for (name, skin) in load_each_builtin().into_iter().skip(1) {
        let tab = &skin.tab;
        for mark in [
            &tab.working,
            &tab.your_turn,
            &tab.approval,
            &tab.question,
            &tab.error,
        ] {
            assert_eq!(text::width(mark), 1, "{name}: `{mark}`");
        }
    }
}

#[test]
fn builtin_prose_rules() {
    for (name, skin) in load_each_builtin() {
        let texts = &skin.text;
        let lines = [
            &texts.greeting_morning,
            &texts.greeting_afternoon,
            &texts.greeting_evening,
            &texts.greeting_night,
        ];
        let intro = skin.intro.texts.values();
        let outro = skin.outro.texts.values();
        for line in lines.into_iter().chain(intro).chain(outro) {
            assert!(!line.contains(['—', ';', ':']), "{name}: `{line}`");
        }
    }
}

#[test]
fn builtin_titles_are_claude_launcher() {
    for (name, skin) in load_each_builtin() {
        assert_eq!(skin.text.title, "CLAUDE\nLAUNCHER", "{name}");
    }
}

#[test]
fn packaged_builtins_carry_no_comment_lines() {
    for (name, bytes) in list_builtin_skins().iter().skip(1) {
        let text = std::str::from_utf8(bytes).unwrap();
        let head = text.split("\n[images]").next().unwrap();
        let comment = head.lines().find(|line| line.trim_start().starts_with('#'));
        assert_eq!(comment, None, "{name}");
    }
}

#[test]
fn packaged_builtins_set_their_own_intro_colors() {
    let defaults = super::IntroColors::default();
    for (name, skin) in load_each_builtin().iter().skip(1) {
        assert_ne!(skin.intro_colors, defaults, "{name}");
    }
}

#[test]
fn builtin_packages_have_no_carriage_returns() {
    for (name, bytes) in list_builtin_skins() {
        assert!(!bytes.contains(&b'\r'), "{name} has a carriage return");
    }
}
