use super::apply::{UpdateEnd, apply_update, describe_update_failure};
use crate::setup::update::InstallKind;

#[test]
fn failure_message_names_reason_and_current_version() {
    assert_eq!(
        describe_update_failure("curl missing", "1.0.3"),
        "Update failed, curl missing. Still on 1.0.3."
    );
}

#[test]
fn npm_and_npx_hand_off_to_the_shell() {
    assert_eq!(
        apply_update(InstallKind::Npm, "1.0.9"),
        UpdateEnd::HandedOff
    );
    assert_eq!(
        apply_update(InstallKind::Npx, "1.0.9"),
        UpdateEnd::HandedOff
    );
}

#[test]
fn cargo_fails_with_the_cargo_command() {
    match apply_update(InstallKind::Cargo, "1.0.9") {
        UpdateEnd::Failed(reason) => assert!(reason.contains("cargo install"), "{reason}"),
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn other_installs_fail_without_running_anything() {
    assert!(matches!(
        apply_update(InstallKind::Other, "1.0.9"),
        UpdateEnd::Failed(_)
    ));
}
