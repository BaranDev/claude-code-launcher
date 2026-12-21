use crossterm::event::KeyCode;

use crate::features::update_prompt::*;
use crate::features::whats_new::WhatsNewPage;
use crate::setup::update::InstallKind;
use crate::skin::builtin_skin;
use crate::term::{ColorMode, Painter};
use crate::ui::Rect;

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

fn state(can_update: bool) -> PromptState {
    PromptState {
        latest: "1.0.9".to_string(),
        selected: 0,
        can_update,
    }
}

fn render_text(state: &PromptState, kind: InstallKind, is_unicode: bool) -> String {
    let painter = Painter::new(ColorMode::TrueColor, is_unicode);
    render_update_prompt(state, kind, &builtin_skin().colors, &painter)
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn key(state: &mut PromptState, code: KeyCode) -> PromptStep {
    handle_prompt_key(state, code)
}

#[test]
fn escape_means_later() {
    assert_eq!(
        key(&mut state(true), KeyCode::Esc),
        PromptStep::Choose(PromptChoice::Later)
    );
}

#[test]
fn right_then_enter_reads_the_changelog() {
    let mut state = state(true);
    assert_eq!(key(&mut state, KeyCode::Right), PromptStep::Redraw);
    assert_eq!(
        key(&mut state, KeyCode::Enter),
        PromptStep::Choose(PromptChoice::ReadChangelog)
    );
}

#[test]
fn enter_on_the_first_button_updates() {
    assert_eq!(
        key(&mut state(true), KeyCode::Enter),
        PromptStep::Choose(PromptChoice::Update)
    );
}

#[test]
fn left_wraps_to_skip_and_tab_moves_forward() {
    let mut state = state(true);
    key(&mut state, KeyCode::Left);
    assert_eq!(
        key(&mut state, KeyCode::Enter),
        PromptStep::Choose(PromptChoice::Skip)
    );
    key(&mut state, KeyCode::Tab);
    assert_eq!(
        key(&mut state, KeyCode::Enter),
        PromptStep::Choose(PromptChoice::Update)
    );
}

#[test]
fn u_updates_only_when_allowed() {
    assert_eq!(
        key(&mut state(true), KeyCode::Char('u')),
        PromptStep::Choose(PromptChoice::Update)
    );
    assert_eq!(key(&mut state(false), KeyCode::Char('u')), PromptStep::Stay);
}

#[test]
fn without_update_the_first_button_is_the_changelog() {
    assert_eq!(
        key(&mut state(false), KeyCode::Enter),
        PromptStep::Choose(PromptChoice::ReadChangelog)
    );
}

#[test]
fn clicking_the_skip_label_skips() {
    let state = state(true);
    let area = Rect {
        x: 10,
        y: 5,
        w: 64,
        h: 8,
    };
    let spans = find_button_spans(&state);
    let (_, skip) = spans
        .iter()
        .find(|(choice, _)| *choice == PromptChoice::Skip)
        .unwrap();
    let column = (area.x + skip.start + 3) as u16;
    assert_eq!(
        handle_prompt_click(&state, column, (area.y + 4) as u16, area),
        PromptStep::Choose(PromptChoice::Skip)
    );
}

#[test]
fn clicking_elsewhere_does_nothing() {
    let state = state(true);
    let area = Rect {
        x: 10,
        y: 5,
        w: 64,
        h: 8,
    };
    assert_eq!(
        handle_prompt_click(&state, (area.x + 3) as u16, (area.y + 2) as u16, area),
        PromptStep::Stay
    );
}

#[test]
fn render_names_the_version_in_unicode_and_ascii() {
    for is_unicode in [true, false] {
        let text = render_text(&state(true), InstallKind::Installer, is_unicode);
        assert!(text.contains("claude-launcher 1.0.9 is out"), "{text}");
        assert!(text.contains(&format!("You have {}.", env!("CARGO_PKG_VERSION"))));
    }
}

#[test]
fn npx_keeps_the_update_button() {
    let text = render_text(&state(true), InstallKind::Npx, true);
    assert!(text.contains("Update"));
    assert!(text.contains("Read changelog"));
    assert!(text.contains("Later"));
    assert!(text.contains("Skip 1.0.9"));
}

#[test]
fn cargo_drops_the_update_button_and_shows_the_manual_line() {
    let text = render_text(&state(false), InstallKind::Cargo, true);
    assert!(!text.contains("Update ]"));
    assert!(text.contains("cargo install"));
}

#[test]
fn only_installer_npm_and_npx_can_update() {
    let allowed = |kind| PromptState::new("1.0.9".to_string(), kind).can_update;
    assert!(allowed(InstallKind::Installer));
    assert!(allowed(InstallKind::Npm));
    assert!(allowed(InstallKind::Npx));
    assert!(!allowed(InstallKind::Cargo));
    assert!(!allowed(InstallKind::Other));
}

#[test]
fn changelog_page_holds_the_releases_between_current_and_latest() {
    let page = build_changelog_page("1.0.9", "1.0.4", true, |_| {
        Ok("## 1.0.9\n- Nine\n## 1.0.5\n- Five\n## 1.0.4\n- Four\n".to_string())
    });
    let versions: Vec<&str> = page.releases.iter().map(|r| r.version.as_str()).collect();
    assert_eq!(versions, ["1.0.9", "1.0.5"]);
    assert!(page.can_update);
    assert_eq!(page.error, None);
    assert!(page.title.contains("1.0.9"));
}

#[test]
fn a_failed_fetch_gives_an_empty_page_with_the_error() {
    let page: WhatsNewPage =
        build_changelog_page("1.0.9", "1.0.4", false, |_| Err("offline".to_string()));
    assert!(page.releases.is_empty());
    assert_eq!(page.error.as_deref(), Some("offline"));
}

#[test]
fn skip_saves_the_version() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = crate::settings::Settings::default();
    assert_eq!(
        save_skipped_version(&mut settings, "1.0.9", folder.path()),
        None
    );
    assert_eq!(settings.skip_version, "1.0.9");
    let loaded = crate::settings::Settings::load(folder.path(), folder.path());
    assert_eq!(loaded.skip_version, "1.0.9");
}

#[test]
fn a_skip_save_failure_comes_back_as_a_message() {
    let folder = tempfile::tempdir().unwrap();
    let blocker = folder.path().join("file");
    std::fs::write(&blocker, "x").unwrap();
    let mut settings = crate::settings::Settings::default();
    let message = save_skipped_version(&mut settings, "1.0.9", &blocker.join("inside"));
    assert!(message.is_some());
}

#[test]
fn the_fetching_render_says_why_it_pauses() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let state = state(true);
    let rows = render_fetching_prompt(
        &state,
        InstallKind::Installer,
        &builtin_skin().colors,
        &painter,
    );
    let text: Vec<String> = rows.iter().map(|line| visible_text(line)).collect();
    assert!(text.join("\n").contains("Fetching the changelog..."));
    assert_eq!(
        rows.len(),
        render_update_prompt(
            &state,
            InstallKind::Installer,
            &builtin_skin().colors,
            &painter
        )
        .len()
    );
}
