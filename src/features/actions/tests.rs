use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::features::actions::actions_box::place_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, count_action_lines, describe_bar,
    is_actions_key, list_bar_items,
};
use crate::skin::builtin_skin;
use crate::term::Painter;
use crate::term::input::Input;

fn press(code: KeyCode, modifiers: KeyModifiers) -> Input {
    Input::Key(KeyEvent::new_with_kind(
        code,
        modifiers,
        KeyEventKind::Press,
    ))
}

fn ctrl_k() -> Input {
    press(KeyCode::Char('k'), KeyModifiers::CONTROL)
}

fn sample_groups(count: usize) -> Vec<ActionGroup> {
    let items = (0..count)
        .map(|index| ActionItem::new(&format!("k{index}"), &format!("action {index}")))
        .collect();
    vec![ActionGroup::new("Sample", items)]
}

#[test]
fn ctrl_k_is_the_actions_key_and_alt_or_plain_k_are_not() {
    let plain = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE);
    let ctrl = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
    let alt = KeyEvent::new(
        KeyCode::Char('k'),
        KeyModifiers::CONTROL | KeyModifiers::ALT,
    );
    assert!(is_actions_key(&ctrl));
    assert!(!is_actions_key(&plain));
    assert!(!is_actions_key(&alt));
}

#[test]
fn ctrl_k_opens_a_closed_box_and_ordinary_keys_pass_through() {
    let groups = sample_groups(3);
    let mut actions = ActionsBox::default();
    assert_eq!(
        actions.take_input(&press(KeyCode::Char('x'), KeyModifiers::NONE), &groups, 40),
        None
    );
    assert!(!actions.is_open());
    assert_eq!(
        actions.take_input(&ctrl_k(), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(actions.is_open());
}

#[test]
fn esc_and_ctrl_k_close_the_open_box() {
    let groups = sample_groups(3);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 40);
    assert_eq!(
        actions.take_input(&press(KeyCode::Esc, KeyModifiers::NONE), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(!actions.is_open());
    actions.take_input(&ctrl_k(), &groups, 40);
    assert_eq!(
        actions.take_input(&ctrl_k(), &groups, 40),
        Some(ActionsStep::Redraw)
    );
    assert!(!actions.is_open());
}

#[test]
fn an_open_box_swallows_other_keys_and_clicks() {
    let groups = sample_groups(3);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 40);
    assert_eq!(
        actions.take_input(&press(KeyCode::Char('q'), KeyModifiers::NONE), &groups, 40),
        Some(ActionsStep::Stay)
    );
    assert_eq!(
        actions.take_input(&Input::Click { col: 1, row: 1 }, &groups, 40),
        Some(ActionsStep::Stay)
    );
    assert!(actions.is_open());
}

#[test]
fn resize_closes_the_open_box() {
    let groups = sample_groups(3);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 40);
    assert!(
        actions
            .take_input(&Input::Resize(100, 30), &groups, 30)
            .is_some()
    );
    assert!(!actions.is_open());
}

#[test]
fn scrolling_stops_at_the_last_line_of_a_tall_list() {
    let groups = sample_groups(30);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 10);
    let lines = count_action_lines(&groups);
    for _ in 0..100 {
        actions.take_input(&press(KeyCode::Down, KeyModifiers::NONE), &groups, 10);
    }
    assert_eq!(actions.scroll(), lines - 7);
    assert_eq!(
        actions.take_input(&press(KeyCode::Down, KeyModifiers::NONE), &groups, 10),
        Some(ActionsStep::Stay)
    );
}

#[test]
fn page_and_wheel_scroll_the_open_box_back_to_the_top() {
    let groups = sample_groups(30);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 10);
    actions.take_input(&press(KeyCode::PageDown, KeyModifiers::NONE), &groups, 10);
    assert_eq!(actions.scroll(), 10.min(count_action_lines(&groups) - 7));
    actions.take_input(&Input::Wheel(-1), &groups, 10);
    actions.take_input(&press(KeyCode::PageUp, KeyModifiers::NONE), &groups, 10);
    assert_eq!(actions.scroll(), 0);
}

#[test]
fn a_short_list_in_a_tall_screen_does_not_scroll() {
    let groups = sample_groups(3);
    let mut actions = ActionsBox::default();
    actions.take_input(&ctrl_k(), &groups, 60);
    assert_eq!(
        actions.take_input(&press(KeyCode::Down, KeyModifiers::NONE), &groups, 60),
        Some(ActionsStep::Stay)
    );
    assert_eq!(actions.scroll(), 0);
}

#[test]
fn bar_items_keep_only_the_bar_entries_in_order() {
    let groups = vec![
        ActionGroup::new(
            "One",
            vec![
                ActionItem::new("a", "hidden"),
                ActionItem::on_bar("b", "shown"),
            ],
        ),
        ActionGroup::new("Two", vec![ActionItem::on_bar("c", "also shown")]),
    ];
    let bar = list_bar_items(&groups);
    assert_eq!(describe_bar(&bar), "b shown   c also shown");
}

#[test]
fn counting_lines_adds_titles_items_and_gaps_between_groups() {
    let groups = vec![
        ActionGroup::new(
            "A",
            vec![ActionItem::new("a", "x"), ActionItem::new("b", "y")],
        ),
        ActionGroup::new("B", vec![ActionItem::new("c", "z")]),
    ];
    assert_eq!(count_action_lines(&groups), 2 + 1 + 1 + 1 + 1);
    assert_eq!(count_action_lines(&[]), 0);
}

#[test]
fn the_box_shows_its_title_keys_and_labels() {
    let skin = builtin_skin();
    let painter = Painter::new(crate::term::ColorMode::TrueColor, true);
    let groups = vec![ActionGroup::new(
        "Chat",
        vec![ActionItem::new("ctrl+r", "rename")],
    )];
    let placed = place_actions_box(&groups, 0, (80, 20), &skin.colors, &painter);
    let text = placed.rows.join("\n");
    assert!(text.contains("Actions"), "{text}");
    assert!(text.contains("ctrl+r"), "{text}");
    assert!(text.contains("rename"), "{text}");
    assert!(text.contains("Up/Down scroll"), "{text}");
}

#[test]
fn a_terminal_too_small_for_the_box_gets_a_one_line_message() {
    let skin = builtin_skin();
    let painter = Painter::new(crate::term::ColorMode::TrueColor, true);
    let placed = place_actions_box(&sample_groups(2), 0, (20, 5), &skin.colors, &painter);
    assert_eq!(placed.rows.len(), 1);
}
