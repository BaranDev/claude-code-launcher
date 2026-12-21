use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::actions_box::place_actions_box;
use crate::features::actions::{ActionsBox, ActionsStep};
use crate::features::issues::form::IssueChoice;
use crate::features::issues::menu::{
    IssuesMenu, IssuesStep, handle_issues_key, list_issues_actions, place_issues_box,
};
use crate::skin::builtin_skin;
use crate::term::input::Input;
use crate::term::{ColorMode, Painter};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl_k() -> Input {
    Input::Key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL))
}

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

fn box_text(rows: &[String]) -> String {
    rows.iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn enter_on_the_first_choice_picks_a_bug_report() {
    let mut menu = IssuesMenu::default();
    assert_eq!(
        handle_issues_key(&mut menu, key(KeyCode::Enter)),
        IssuesStep::Pick(IssueChoice::ReportBug)
    );
}

#[test]
fn down_then_enter_picks_a_feature_request_and_up_goes_back() {
    let mut menu = IssuesMenu::default();
    assert_eq!(
        handle_issues_key(&mut menu, key(KeyCode::Down)),
        IssuesStep::Redraw
    );
    assert_eq!(
        handle_issues_key(&mut menu, key(KeyCode::Enter)),
        IssuesStep::Pick(IssueChoice::RequestFeature)
    );
    handle_issues_key(&mut menu, key(KeyCode::Up));
    assert_eq!(menu.selected, 0);
    handle_issues_key(&mut menu, key(KeyCode::Up));
    assert_eq!(menu.selected, 1, "Up from the first choice wraps");
}

#[test]
fn esc_goes_back_without_picking() {
    let mut menu = IssuesMenu::default();
    assert_eq!(
        handle_issues_key(&mut menu, key(KeyCode::Esc)),
        IssuesStep::Close
    );
}

#[test]
fn ctrl_k_lists_the_menu_keys_and_esc_closes_only_the_list() {
    let groups = list_issues_actions();
    let mut actions = ActionsBox::default();
    assert_eq!(
        actions.take_input(&ctrl_k(), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(actions.is_open());
    let colors = builtin_skin().colors;
    let painter = Painter::new(ColorMode::TrueColor, true);
    let text = box_text(&place_actions_box(&groups, 0, (100, 40), &colors, &painter).rows);
    for keys in ["Up/Down", "Enter", "Esc", "ctrl+k"] {
        assert!(text.contains(keys), "{keys} missing from {text}");
    }
    actions.take_input(&Input::Key(key(KeyCode::Esc)), &groups, 40);
    assert!(!actions.is_open());
}

#[test]
fn the_menu_box_shows_both_choices_and_its_footer() {
    let colors = builtin_skin().colors;
    let painter = Painter::new(ColorMode::TrueColor, true);
    let menu = IssuesMenu { selected: 1 };
    let rows = place_issues_box(&menu, (100, 40), &colors, &painter).rows;
    let text = box_text(&rows);
    assert!(text.contains("Report a bug"), "{text}");
    assert!(text.contains("Request a feature"), "{text}");
    assert!(
        text.contains("Up/Down move   Enter choose   Esc back   ctrl+k actions"),
        "{text}"
    );
}

#[test]
fn the_menu_copy_is_plain_prose() {
    let colors = builtin_skin().colors;
    let painter = Painter::new(ColorMode::TrueColor, true);
    let text =
        box_text(&place_issues_box(&IssuesMenu::default(), (100, 40), &colors, &painter).rows);
    for banned in [':', ';', '\u{2014}'] {
        assert!(!text.contains(banned), "{banned} in {text}");
    }
}
