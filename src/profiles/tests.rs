use std::fs;
use std::path::Path;

use super::choose::is_at_limit;
use super::{AtLimit, Profiles, copy_chat_to};
use crate::account::limits::{LimitWindow, UsageLimits};

fn full() -> UsageLimits {
    UsageLimits {
        five_hour: Some(LimitWindow {
            used_percent: 100,
            resets_ms: None,
        }),
        seven_day: None,
    }
}

#[test]
fn a_new_profile_gets_its_own_folder_and_the_same_look() {
    let home = tempfile::tempdir().unwrap();
    let main = home.path().join(".claude").join("launcher");
    fs::create_dir_all(main.join("skins")).unwrap();
    fs::write(main.join("settings.toml"), "skin = \"voyage\"\n").unwrap();
    fs::write(main.join("skins").join("mine.cclskin"), "x").unwrap();
    let mut profiles = Profiles::default();
    let work = profiles.add("My Work", home.path(), &main).unwrap();
    assert_eq!(work.dir, home.path().join(".claude-my-work"));
    assert!(work.dir.join("launcher/settings.toml").is_file());
    assert!(work.dir.join("launcher/skins/mine.cclskin").is_file());
    assert!(!work.dir.join(".credentials.json").exists());
    assert!(profiles.add("my work", home.path(), &main).is_err());
    assert!(profiles.add("Main", home.path(), &main).is_err());
    assert!(profiles.add("///", home.path(), &main).is_err());
    profiles.save(&main).unwrap();
    assert_eq!(Profiles::load(&main), profiles);
    assert_eq!(profiles.find_name_of(&work.dir), "My Work");
}

#[test]
fn a_folder_rule_covers_folders_inside_it_and_the_closest_one_wins() {
    let main = tempfile::tempdir().unwrap();
    let mut profiles = Profiles::default();
    let work = profiles.add("Work", main.path(), main.path()).unwrap();
    profiles.set_folder_rule(Path::new("/code"), Some("Work"));
    profiles.set_folder_rule(Path::new("/code/hobby"), Some("Main"));
    let find = |folder: &str| {
        profiles
            .find_profile_for_folder(Path::new(folder), main.path(), main.path())
            .map(|profile| profile.name)
    };
    assert_eq!(find("/code/app"), Some("Work".to_string()));
    assert_eq!(find("/code/hobby/game"), None);
    assert_eq!(find("/other"), None);
    let already_there =
        profiles.find_profile_for_folder(Path::new("/code/app"), &work.dir, main.path());
    assert_eq!(already_there, None);
}

#[test]
fn a_full_account_moves_on_only_when_asked_and_never_for_a_folder_with_a_rule() {
    let main = tempfile::tempdir().unwrap();
    let mut profiles = Profiles::default();
    let first = profiles.add("First", main.path(), main.path()).unwrap();
    profiles.add("Second", main.path(), main.path()).unwrap();
    let limits = |dir: &Path| match dir == first.dir {
        true => Some(full()),
        false => Some(UsageLimits::default()),
    };
    let find = |profiles: &Profiles, folder: &str| {
        profiles
            .find_profile_with_room(Path::new(folder), main.path(), main.path(), &limits)
            .map(|profile| profile.name)
    };
    assert_eq!(profiles.at_limit, AtLimit::Ask);
    profiles.at_limit = AtLimit::Stay;
    assert_eq!(find(&profiles, "/a"), None);
    profiles.at_limit = AtLimit::Switch;
    assert_eq!(find(&profiles, "/a"), Some("Second".to_string()));
    profiles.set_folder_rule(Path::new("/a"), Some("Main"));
    assert_eq!(find(&profiles, "/a/b"), None);
    assert!(is_at_limit(&full()));
    assert!(!is_at_limit(&UsageLimits::default()));
}

#[test]
fn the_first_account_with_room_wins_and_one_without_a_login_is_skipped() {
    let home = tempfile::tempdir().unwrap();
    let main = home.path().join(".claude");
    let mut profiles = Profiles::default();
    let first = profiles.add("First", home.path(), &main).unwrap();
    let second = profiles.add("Second", home.path(), &main).unwrap();
    let find = |active: &Path, signed_out: &Path| {
        let limits = |dir: &Path| (dir != signed_out).then(UsageLimits::default);
        profiles
            .find_profile_with_room(Path::new("/a"), active, &main, &limits)
            .map(|profile| profile.name)
    };
    let nobody = Path::new("");
    assert_eq!(find(&second.dir, nobody), Some("Main".to_string()));
    assert_eq!(find(&main, nobody), Some("First".to_string()));
    assert_eq!(find(&main, &first.dir), Some("Second".to_string()));
}

#[test]
fn a_chat_is_copied_and_a_longer_copy_is_kept() {
    let home = tempfile::tempdir().unwrap();
    let mut profiles = Profiles::default();
    let work = profiles.add("Work", home.path(), home.path()).unwrap();
    let project = home.path().join("projects").join("D--app");
    fs::create_dir_all(&project).unwrap();
    let transcript = project.join("abc.jsonl");
    fs::write(&transcript, "one\n").unwrap();
    copy_chat_to(&transcript, &work).unwrap();
    let copy = work.dir.join("projects/D--app/abc.jsonl");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "one\n");
    fs::write(&copy, "one\ntwo\n").unwrap();
    copy_chat_to(&transcript, &work).unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "one\ntwo\n");
    fs::write(&transcript, "one\ntwo\nthree\n").unwrap();
    copy_chat_to(&transcript, &work).unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "one\ntwo\nthree\n");
    fs::write(&copy, "one\nonly here\n").unwrap();
    assert!(copy_chat_to(&transcript, &work).is_err());
    assert_eq!(fs::read_to_string(&copy).unwrap(), "one\nonly here\n");
}
