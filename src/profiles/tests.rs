use std::fs;
use std::path::{Path, PathBuf};

use super::choose::{FullLimit, is_out_of_room};
use super::{AtLimit, Profile, Profiles, SwitchPoints, copy_chat_to};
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
fn a_new_profile_gets_its_own_folder_and_a_name_nobody_else_has() {
    let home = tempfile::tempdir().unwrap();
    let main = home.path().join(".claude").join("launcher");
    let mut profiles = Profiles::default();
    let work = profiles.add("My Work", home.path()).unwrap();
    assert_eq!(work.dir, home.path().join(".claude-my-work"));
    assert_eq!(fs::read_dir(&work.dir).unwrap().count(), 0);
    assert!(profiles.add("my work", home.path()).is_err());
    assert!(profiles.add("Main", home.path()).is_err());
    assert!(profiles.add("///", home.path()).is_err());
    profiles.save(&main).unwrap();
    assert_eq!(Profiles::load(&main), profiles);
    assert_eq!(profiles.find_name_of(&work.dir), "My Work");
}

#[test]
fn a_folder_rule_covers_folders_inside_it_and_the_closest_one_wins() {
    let main = tempfile::tempdir().unwrap();
    let mut profiles = Profiles::default();
    let work = profiles.add("Work", main.path()).unwrap();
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
    let first = profiles.add("First", main.path()).unwrap();
    profiles.add("Second", main.path()).unwrap();
    let limits = |dir: &Path| match dir == first.dir {
        true => Some(full()),
        false => Some(UsageLimits::default()),
    };
    let find = |profiles: &Profiles, folder: &str| {
        profiles
            .find_profile_with_room(Path::new(folder), main.path(), main.path(), true, &limits)
            .map(|profile| profile.name)
    };
    assert_eq!(profiles.at_limit, AtLimit::Ask);
    profiles.at_limit = AtLimit::Stay;
    assert_eq!(find(&profiles, "/a"), None);
    profiles.at_limit = AtLimit::Switch;
    assert_eq!(find(&profiles, "/a"), Some("Second".to_string()));
    profiles.set_folder_rule(Path::new("/a"), Some("Main"));
    assert_eq!(find(&profiles, "/a/b"), None);
    assert!(is_out_of_room(&full()));
    assert!(!is_out_of_room(&UsageLimits::default()));
}

#[test]
fn the_first_account_with_room_wins_and_one_without_a_login_is_skipped() {
    let home = tempfile::tempdir().unwrap();
    let main = home.path().join(".claude");
    let mut profiles = Profiles::default();
    let first = profiles.add("First", home.path()).unwrap();
    let second = profiles.add("Second", home.path()).unwrap();
    let find = |active: &Path, signed_out: &Path| {
        let limits = |dir: &Path| (dir != signed_out).then(UsageLimits::default);
        profiles
            .find_profile_with_room(Path::new("/a"), active, &main, true, &limits)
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
    let work = profiles.add("Work", home.path()).unwrap();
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

#[test]
fn the_helper_files_of_a_chat_move_with_it() {
    let home = tempfile::tempdir().unwrap();
    let work = Profiles::default().add("Work", home.path()).unwrap();
    let project = home.path().join("projects").join("D--app");
    let helpers = project.join("abc").join("subagents");
    fs::create_dir_all(&helpers).unwrap();
    let transcript = project.join("abc.jsonl");
    fs::write(&transcript, "one\n").unwrap();
    fs::write(helpers.join("agent-1.jsonl"), "first\n").unwrap();
    fs::write(helpers.join("agent-2.jsonl"), "second\n").unwrap();
    let copies = work.dir.join("projects/D--app/abc/subagents");
    fs::create_dir_all(&copies).unwrap();
    fs::write(copies.join("agent-2.jsonl"), "second\nlonger here\n").unwrap();
    copy_chat_to(&transcript, &work).unwrap();
    let read = |name: &str| fs::read_to_string(copies.join(name)).unwrap();
    assert_eq!(read("agent-1.jsonl"), "first\n");
    assert_eq!(read("agent-2.jsonl"), "second\nlonger here\n");
}

#[test]
fn an_account_is_full_at_the_chosen_percentages() {
    let window = |used_percent| {
        Some(LimitWindow {
            used_percent,
            resets_ms: None,
        })
    };
    let used = |five_hour, seven_day| UsageLimits {
        five_hour: window(five_hour),
        seven_day: window(seven_day),
    };
    let mut profiles = Profiles::default();
    assert_eq!(
        profiles.find_switch_reason(&used(99, 5)),
        Some(FullLimit::FiveHour(99))
    );
    assert_eq!(profiles.find_switch_reason(&used(98, 98)), None);
    profiles.switch_at = SwitchPoints {
        five_hour_percent: 80,
        seven_day_percent: 50,
    };
    assert_eq!(
        profiles.find_switch_reason(&used(10, 51)),
        Some(FullLimit::SevenDay(51))
    );
    assert_eq!(profiles.find_switch_reason(&used(79, 49)), None);
}

#[test]
fn an_account_that_is_almost_full_is_only_offered_when_nothing_else_works() {
    let other = Profile {
        name: "Work".to_string(),
        dir: PathBuf::from("work"),
    };
    let profiles = Profiles {
        others: vec![other.clone()],
        ..Profiles::default()
    };
    let almost = |_: &Path| {
        let mut limits = full();
        limits.five_hour.as_mut().unwrap().used_percent = 99;
        Some(limits)
    };
    let main = Path::new("main");
    let find =
        |is_stuck| profiles.find_profile_with_room(Path::new("/a"), main, main, is_stuck, &almost);
    assert_eq!(find(false), None);
    assert_eq!(find(true), Some(other));
}

#[test]
fn stopping_auto_switch_keeps_the_message_and_never_turns_one_on() {
    let stop = |at_limit| {
        let mut profiles = Profiles {
            at_limit,
            ..Profiles::default()
        };
        profiles.stop_auto_switch();
        profiles.at_limit
    };
    assert_eq!(stop(AtLimit::Switch), AtLimit::Ask);
    assert_eq!(stop(AtLimit::Ask), AtLimit::Ask);
    assert_eq!(stop(AtLimit::Stay), AtLimit::Stay);
}

#[test]
fn the_launcher_opens_with_the_account_chosen_last() {
    let first_dir = PathBuf::from("first");
    let work = Profile {
        name: "Work".to_string(),
        dir: PathBuf::from("work"),
    };
    let mut profiles = Profiles {
        others: vec![work.clone()],
        ..Profiles::default()
    };
    let open = |profiles: &Profiles| profiles.find_last_chosen(&first_dir).dir;
    assert_eq!(open(&profiles), first_dir);
    profiles.set_main("Work");
    assert_eq!(open(&profiles), work.dir);
    profiles.last_chosen = Some(first_dir.clone());
    assert_eq!(open(&profiles), first_dir);
    profiles.last_chosen = Some(PathBuf::from("gone"));
    assert_eq!(open(&profiles), work.dir);
}

#[test]
fn accounts_saved_before_the_percentages_still_load() {
    let main = tempfile::tempdir().unwrap();
    let old = "at_limit = \"switch\"\nfolders = []\n\n[[others]]\nname = \"Work\"\ndir = \"/w\"\n";
    fs::write(main.path().join("profiles.toml"), old).unwrap();
    let mut profiles = Profiles::load(main.path());
    assert_eq!(profiles.at_limit, AtLimit::Switch);
    assert_eq!(profiles.others[0].name, "Work");
    assert_eq!(profiles.switch_at, SwitchPoints::default());
    profiles.switch_at.five_hour_percent = 70;
    profiles.save(main.path()).unwrap();
    assert_eq!(Profiles::load(main.path()), profiles);
}

#[test]
fn an_account_over_the_percentage_is_used_only_when_the_open_one_is_stuck() {
    let home = tempfile::tempdir().unwrap();
    let mut profiles = Profiles {
        at_limit: AtLimit::Switch,
        ..Profiles::default()
    };
    let first = profiles.add("First", home.path()).unwrap();
    let nearly = |_: &Path| {
        Some(UsageLimits {
            five_hour: Some(LimitWindow {
                used_percent: 99,
                resets_ms: None,
            }),
            seven_day: None,
        })
    };
    let others = [first.clone()];
    assert_eq!(profiles.pick_with_room(&others, false, &nearly), None);
    assert_eq!(profiles.pick_with_room(&others, true, &nearly), Some(first));
}

#[test]
fn the_main_account_comes_first_and_folder_rules_follow_its_name() {
    let home = tempfile::tempdir().unwrap();
    let first_dir = home.path().join(".claude");
    let mut profiles = Profiles::default();
    profiles.add("Work", home.path()).unwrap();
    profiles.set_folder_rule(Path::new("/code"), Some("Main"));
    let names = |profiles: &Profiles| -> Vec<String> {
        let all = profiles.list_all(&first_dir);
        all.into_iter().map(|profile| profile.name).collect()
    };
    profiles.set_main("Work");
    assert_eq!(names(&profiles), ["Work", "First account"]);
    assert_eq!(
        profiles.find_rule_for(Path::new("/code")),
        Some("First account")
    );
    let launcher = first_dir.join("launcher");
    profiles.save(&launcher).unwrap();
    assert_eq!(Profiles::load(&launcher), profiles);
    profiles.set_main("First account");
    assert_eq!(names(&profiles), ["Main", "Work"]);
    assert_eq!(profiles.find_rule_for(Path::new("/code")), Some("Main"));
    profiles.set_main("Work");
    profiles.forget("Work");
    assert_eq!(names(&profiles), ["Main"]);
    assert_eq!(profiles.find_rule_for(Path::new("/code")), Some("Main"));
}

#[test]
fn a_renamed_account_keeps_its_folder_its_rules_and_its_place() {
    let home = tempfile::tempdir().unwrap();
    let first_dir = home.path().join(".claude");
    let mut profiles = Profiles::default();
    let work = profiles.add("Work", home.path()).unwrap();
    profiles.set_folder_rule(Path::new("/code"), Some("Work"));
    profiles.set_main("Work");
    profiles.rename("Work", " Office ").unwrap();
    assert_eq!(profiles.find_name_of(&work.dir), "Office");
    assert_eq!(profiles.find_rule_for(Path::new("/code")), Some("Office"));
    assert_eq!(profiles.find_main_profile(&first_dir).dir, work.dir);
    profiles.rename("First account", "Private").unwrap();
    assert_eq!(profiles.find_name_of(&first_dir), "Private");
    for taken in ["Private", "office", "Main", "First account", "", "///"] {
        assert!(
            profiles.rename("Office", taken).is_err() || taken == "office",
            "{taken}"
        );
    }
    assert!(profiles.add("Work", home.path()).is_err());
    profiles.set_main("Private");
    profiles.rename("Private", "Main").unwrap();
    assert_eq!(profiles.first_name, None);
}
