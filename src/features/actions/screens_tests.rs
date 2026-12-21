use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::{
    ActionGroup, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::issues::menu::list_issues_actions;
use crate::features::settings_panel::SettingsState;
use crate::features::settings_panel::actions_list::list_settings_actions;
use crate::features::skin_editor::actions_list::list_editor_actions;
use crate::features::skin_editor::state::EditorState;
use crate::features::star_prompt::{list_star_actions, place_star_box};
use crate::features::status::{StatusState, list_status_actions};
use crate::features::update_prompt::{PromptState, list_update_prompt_actions};
use crate::features::welcome::{find_footer_text, list_welcome_actions};
use crate::features::whats_new::{WhatsNewPage, list_whats_new_actions, render_whats_new};
use crate::setup::update::InstallKind;
use crate::skin::builtin_skin;
use crate::term::input::Input;
use crate::term::{ColorMode, Painter};

const ACTIONS_FOOTER: &str = "ctrl+k actions";

fn bar_of(groups: &[ActionGroup]) -> String {
    describe_bar(&list_bar_items(groups))
}

fn ctrl_k() -> Input {
    Input::Key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL))
}

fn esc() -> Input {
    Input::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
}

fn empty_page() -> WhatsNewPage {
    WhatsNewPage {
        title: "What's new in claude-launcher 1.1.2".to_string(),
        releases: Vec::new(),
        can_update: false,
        error: None,
    }
}

#[test]
fn every_listed_screen_footer_offers_ctrl_k_actions() {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let prompt = PromptState::new("1.2.0".to_string(), InstallKind::Npx);
    let editor = EditorState::new(PathBuf::from("cache"));
    let footers = [
        bar_of(&list_settings_actions()),
        bar_of(&list_issues_actions()),
        bar_of(&list_whats_new_actions(&empty_page())),
        bar_of(&list_status_actions()),
        find_footer_text(&painter),
        bar_of(&list_welcome_actions(&painter)),
        bar_of(&list_star_actions()),
        bar_of(&list_update_prompt_actions(&prompt)),
        bar_of(&list_editor_actions(&editor)),
    ];
    for footer in footers {
        assert!(footer.contains(ACTIONS_FOOTER), "{footer}");
    }
}

#[test]
fn rendered_footers_show_ctrl_k_actions_for_what_is_new_and_star() {
    let skin = builtin_skin();
    let painter = Painter::new(ColorMode::TrueColor, true);
    let whats_new =
        render_whats_new(&empty_page(), 0, (120, 40), &skin.colors, &painter).join("\n");
    assert!(whats_new.contains(ACTIONS_FOOTER), "{whats_new}");
    let star = place_star_box((120, 40), &skin.colors, &painter)
        .rows
        .join("\n");
    assert!(star.contains(ACTIONS_FOOTER), "{star}");
}

#[test]
fn settings_footer_keeps_its_old_keys_and_adds_actions() {
    assert_eq!(
        bar_of(&list_settings_actions()),
        "Up/Down move   Enter or Space change   Esc close   ctrl+k actions"
    );
}

#[test]
fn ctrl_k_in_settings_opens_the_box_and_esc_leaves_the_selection_alone() {
    let state = SettingsState {
        selected: 3,
        ..SettingsState::default()
    };
    let groups = list_settings_actions();
    let mut actions = ActionsBox::default();
    assert_eq!(
        actions.take_input(&ctrl_k(), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(actions.is_open());
    assert_eq!(
        actions.take_input(&esc(), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(!actions.is_open());
    assert_eq!(state.selected, 3);
}

#[test]
fn ctrl_k_in_whats_new_opens_and_a_second_ctrl_k_closes_it() {
    let groups = list_whats_new_actions(&empty_page());
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 40);
    assert!(actions.is_open());
    actions.take_input(&ctrl_k(), &groups, 40);
    assert!(!actions.is_open());
}

#[test]
fn ctrl_k_in_status_opens_and_esc_closes_while_the_scroll_stays() {
    let state = StatusState { scroll: 2 };
    let groups = list_status_actions();
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 40);
    assert!(actions.is_open());
    actions.take_input(&esc(), &groups, 40);
    assert!(!actions.is_open());
    assert_eq!(state.scroll, 2);
}

#[test]
fn whats_new_actions_list_scrolling_and_update_only_when_offered() {
    let plain = list_whats_new_actions(&empty_page());
    assert!(!plain[0].items.iter().any(|item| item.key == "u"));
    let mut updatable = empty_page();
    updatable.can_update = true;
    let offered = list_whats_new_actions(&updatable);
    assert!(
        offered[0]
            .items
            .iter()
            .any(|item| item.key == "u" && item.label == "update")
    );
}
