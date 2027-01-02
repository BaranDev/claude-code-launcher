use std::time::{SystemTime, UNIX_EPOCH};

use super::check::*;
use crate::setup::update::InstallKind;

#[test]
fn offers_only_newer_unskipped_versions() {
    assert!(should_offer("1.0.4", "1.0.3", ""));
    assert!(!should_offer("1.0.4", "1.0.3", "1.0.4"));
    assert!(should_offer("1.0.5", "1.0.3", "1.0.4"));
    assert!(!should_offer("1.0.3", "1.0.3", ""));
    assert!(!should_offer("garbage", "1.0.3", ""));
}

#[test]
fn future_timestamp_is_not_fresh() {
    let cache = UpdateCache {
        checked_at: 2_000,
        latest: "1.0.4".into(),
        source: "Npm".into(),
    };
    assert!(is_cache_fresh(&cache, "Npm", 2_000 + 10_799));
    assert!(!is_cache_fresh(&cache, "Npm", 2_000 + 10_800));
    assert!(!is_cache_fresh(&cache, "Npm", 1_000));
    assert!(!is_cache_fresh(&cache, "Winget", 2_000));
}

#[test]
fn corrupt_cache_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("update-check.json"), "{not json").unwrap();
    assert!(read_cache(dir.path()).is_none());
}

#[test]
fn fresh_cache_skips_the_fetch_and_force_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    write_cache(
        dir.path(),
        &UpdateCache {
            checked_at: now,
            latest: "1.0.9".into(),
            source: "Npm".into(),
        },
    )
    .unwrap();
    let cached = start_update_check(dir.path().into(), InstallKind::Npm, false, || {
        panic!("fetched")
    });
    assert_eq!(cached.recv().unwrap(), Ok("1.0.9".to_string()));
    let forced = start_update_check(dir.path().into(), InstallKind::Npm, true, || {
        Ok("2.0.0".to_string())
    });
    assert_eq!(forced.recv().unwrap(), Ok("2.0.0".to_string()));
    assert_eq!(read_cache(dir.path()).unwrap().latest, "2.0.0");
}

#[test]
fn failed_fetch_offers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let result = start_update_check(dir.path().into(), InstallKind::Npm, false, || {
        Err("offline".into())
    })
    .recv()
    .unwrap();
    assert!(result.is_err());
    assert!(read_cache(dir.path()).is_none());
}

#[test]
fn env_switch_disables_the_check() {
    assert!(!is_check_allowed(true, &|name| (name
        == "CLAUDE_LAUNCHER_NO_UPDATE_CHECK")
        .then(|| "1".into())));
    assert!(!is_check_allowed(false, &|_| None));
    assert!(is_check_allowed(true, &|_| None));
}
