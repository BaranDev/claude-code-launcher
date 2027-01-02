use std::sync::mpsc;

use super::SettingsState;
use super::updates_rows::{begin_check, describe_check, finish_check};
use crate::setup::update::InstallKind;

#[test]
fn a_newer_version_asks_for_enter() {
    let outcome = describe_check(&Ok("9.9.9".to_string()), "1.0.5");
    assert_eq!(
        outcome.message,
        "claude-launcher 9.9.9 is out. Press enter to see it."
    );
    assert_eq!(outcome.found, Some("9.9.9".to_string()));
}

#[test]
fn the_same_or_an_older_version_says_so() {
    for latest in ["1.0.5", "1.0.4"] {
        let outcome = describe_check(&Ok(latest.to_string()), "1.0.5");
        assert_eq!(outcome.message, "You have the newest version.");
        assert_eq!(outcome.found, None);
    }
}

#[test]
fn an_error_keeps_its_reason() {
    let outcome = describe_check(&Err("no network".to_string()), "1.0.5");
    assert_eq!(outcome.message, "Could not check, no network.");
    assert_eq!(outcome.found, None);
}

#[test]
fn begin_check_shows_the_waiting_message_and_runs_the_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = SettingsState {
        found_update: Some("9.9.9".to_string()),
        ..SettingsState::default()
    };
    let receiver = begin_check(&mut state, dir.path().into(), InstallKind::Npm, || {
        Ok("2.0.0".to_string())
    });
    assert_eq!(state.message.as_deref(), Some("Checking for updates..."));
    assert_eq!(state.found_update, None);
    assert_eq!(receiver.recv().unwrap(), Ok("2.0.0".to_string()));
}

#[test]
fn finish_check_waits_while_the_answer_is_missing() {
    let (_sender, receiver) = mpsc::channel();
    let mut pending = Some(receiver);
    let mut state = SettingsState::default();
    assert!(!finish_check(&mut state, &mut pending, "1.0.5"));
    assert!(pending.is_some());
    assert_eq!(state.message, None);
}

#[test]
fn finish_check_stores_the_answer_and_drops_the_receiver() {
    let (sender, receiver) = mpsc::channel();
    sender.send(Ok("9.9.9".to_string())).unwrap();
    let mut pending = Some(receiver);
    let mut state = SettingsState::default();
    assert!(finish_check(&mut state, &mut pending, "1.0.5"));
    assert!(pending.is_none());
    assert_eq!(state.found_update, Some("9.9.9".to_string()));
    assert_eq!(
        state.message.as_deref(),
        Some("claude-launcher 9.9.9 is out. Press enter to see it.")
    );
}

#[test]
fn finish_check_reports_a_check_that_died() {
    let (sender, receiver) = mpsc::channel::<Result<String, String>>();
    drop(sender);
    let mut pending = Some(receiver);
    let mut state = SettingsState::default();
    assert!(finish_check(&mut state, &mut pending, "1.0.5"));
    assert!(pending.is_none());
    assert_eq!(
        state.message.as_deref(),
        Some("Could not check, the check stopped.")
    );
}

#[test]
fn finish_check_without_a_check_does_nothing() {
    let mut state = SettingsState::default();
    assert!(!finish_check(&mut state, &mut None, "1.0.5"));
}
