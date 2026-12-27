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
    assert_eq!(apply_update(InstallKind::Npm), UpdateEnd::HandedOff);
    assert_eq!(apply_update(InstallKind::Npx), UpdateEnd::HandedOff);
}

#[test]
fn store_copies_fail_with_the_command_of_their_store() {
    for (kind, command) in [
        (InstallKind::Cargo, "cargo install --force"),
        (InstallKind::Winget, "winget upgrade"),
        (InstallKind::Homebrew, "brew upgrade"),
        (InstallKind::Scoop, "scoop update"),
        (InstallKind::Chocolatey, "choco upgrade"),
    ] {
        match apply_update(kind) {
            UpdateEnd::Failed(reason) => assert!(reason.contains(command), "{reason}"),
            other => panic!("expected Failed, got {other:?}"),
        }
    }
}

#[test]
fn other_installs_fail_without_running_anything() {
    assert!(matches!(
        apply_update(InstallKind::Other),
        UpdateEnd::Failed(_)
    ));
}
