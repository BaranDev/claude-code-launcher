use super::offer::*;
use crate::setup::update::InstallKind;

fn session_with_latest(latest: &str) -> UpdateSession {
    let mut updates = UpdateSession::idle(InstallKind::Installer);
    updates.latest = Some(latest.to_string());
    updates
}

#[test]
fn late_offer_waits_when_a_key_was_pressed() {
    let mut updates = session_with_latest("9.9.9");
    assert_eq!(updates.take_offer("", true, true), None);
    assert!(!updates.is_shown);
}

#[test]
fn offer_is_shown_once_per_process() {
    let mut updates = session_with_latest("9.9.9");
    assert_eq!(
        updates.take_offer("", false, true),
        Some("9.9.9".to_string())
    );
    assert_eq!(updates.take_offer("", false, false), None);
}

#[test]
fn a_failed_update_silences_the_offer() {
    let mut updates = session_with_latest("9.9.9");
    updates.failure = Some("x".into());
    assert_eq!(updates.take_offer("", false, true), None);
}

#[test]
fn skipped_version_is_not_offered() {
    let mut updates = session_with_latest("9.9.9");
    assert_eq!(updates.take_offer("9.9.9", false, true), None);
}

#[test]
fn keys_do_not_hold_back_a_later_picker() {
    let mut updates = session_with_latest("9.9.9");
    assert_eq!(
        updates.take_offer("", true, false),
        Some("9.9.9".to_string())
    );
}

#[test]
fn an_older_or_equal_version_is_not_offered() {
    let mut updates = session_with_latest("0.0.1");
    assert_eq!(updates.take_offer("", false, true), None);
}

#[test]
fn nothing_is_offered_before_the_check_answers() {
    let mut updates = UpdateSession::idle(InstallKind::Installer);
    updates.poll();
    assert_eq!(updates.take_offer("", false, true), None);
}

#[test]
fn poll_picks_up_the_answer_once_it_arrives() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut updates = UpdateSession::with_receiver(InstallKind::Npm, receiver);
    updates.poll();
    assert_eq!(updates.latest, None);
    sender.send(Ok("9.9.9".to_string())).unwrap();
    updates.poll();
    assert_eq!(updates.latest.as_deref(), Some("9.9.9"));
}

#[test]
fn a_failed_check_leaves_no_latest() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut updates = UpdateSession::with_receiver(InstallKind::Npm, receiver);
    sender.send(Err("offline".to_string())).unwrap();
    updates.poll();
    assert_eq!(updates.latest, None);
    assert_eq!(updates.failure, None);
}

#[test]
fn start_stays_idle_when_the_setting_is_off() {
    let folder = tempfile::tempdir().unwrap();
    let settings = crate::settings::Settings {
        update_check: false,
        ..Default::default()
    };
    let mut updates = UpdateSession::start(folder.path(), &settings, InstallKind::Installer);
    updates.poll();
    assert_eq!(updates.latest, None);
}

#[test]
fn keys_seen_in_the_first_picker_hold_the_offer_across_a_skin_switch() {
    let mut updates = session_with_latest("9.9.9");
    updates.note_key_pressed();
    updates.finish_picker(true);
    assert!(updates.is_first_picker);
    let (seen, first) = (updates.has_seen_keys, updates.is_first_picker);
    assert_eq!(updates.take_offer("", seen, first), None);
}

#[test]
fn a_later_picker_ignores_the_key_rule() {
    let mut updates = session_with_latest("9.9.9");
    updates.note_key_pressed();
    updates.finish_picker(false);
    assert!(!updates.is_first_picker);
    let (seen, first) = (updates.has_seen_keys, updates.is_first_picker);
    assert_eq!(
        updates.take_offer("", seen, first),
        Some("9.9.9".to_string())
    );
}

#[test]
fn a_requested_offer_ignores_the_typing_and_skip_rules() {
    let mut updates = UpdateSession::idle(InstallKind::Installer);
    updates.request_offer("9.9.9".to_string());
    assert_eq!(
        updates.take_offer("9.9.9", true, true),
        Some("9.9.9".to_string())
    );
    assert_eq!(updates.take_offer("", false, false), None);
}

#[test]
fn a_requested_offer_still_needs_a_newer_version() {
    let mut updates = UpdateSession::idle(InstallKind::Installer);
    updates.request_offer("0.0.1".to_string());
    assert_eq!(updates.take_offer("", false, true), None);
}

#[test]
fn a_requested_offer_shows_again_after_an_earlier_offer() {
    let mut updates = session_with_latest("9.9.9");
    updates.take_offer("", false, true);
    updates.request_offer("9.9.9".to_string());
    assert_eq!(
        updates.take_offer("", true, true),
        Some("9.9.9".to_string())
    );
}

fn answer_check(updates: &mut UpdateSession, latest: &str) {
    let (sender, receiver) = std::sync::mpsc::channel();
    sender.send(Ok(latest.to_string())).unwrap();
    updates.expect_answer(receiver);
    updates.poll();
}

#[test]
fn a_check_after_a_chat_offers_only_a_version_not_shown_yet() {
    let mut updates = session_with_latest("9.9.8");
    assert!(updates.take_offer("", false, true).is_some());
    answer_check(&mut updates, "9.9.8");
    assert_eq!(updates.take_offer("", false, true), None);
    answer_check(&mut updates, "9.9.9");
    assert_eq!(
        updates.take_offer("", false, true),
        Some("9.9.9".to_string())
    );
}

#[test]
fn a_check_after_a_chat_waits_while_keys_are_pressed() {
    let mut updates = session_with_latest("9.9.8");
    updates.finish_picker(false);
    updates.note_key_pressed();
    let (_sender, receiver) = std::sync::mpsc::channel();
    updates.expect_answer(receiver);
    assert!(updates.is_first_picker);
    assert!(!updates.has_seen_keys);
}
