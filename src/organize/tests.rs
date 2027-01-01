use std::collections::{BTreeSet, HashSet};
use std::fs;

use super::*;

fn to_ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn read_members(organization: &Organization, name: &str) -> Vec<String> {
    organization
        .groups
        .iter()
        .find(|group| group.name == name)
        .map(|group| group.members.clone())
        .unwrap_or_default()
}

#[test]
fn favorites_and_groups_survive_a_save_and_load() {
    let launcher = tempfile::tempdir().unwrap();
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("a");
    let group_id = organization.move_to_group(&to_ids(&["b", "c"]), "auth");
    organization.toggle_favorite_group(&group_id);
    organization.save(launcher.path()).unwrap();
    assert_eq!(Organization::load(launcher.path()), organization);
}

#[test]
fn save_creates_the_launcher_folder_and_writes_groups_toml() {
    let root = tempfile::tempdir().unwrap();
    let launcher = root.path().join("launcher");
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("a");
    organization.save(&launcher).unwrap();
    assert!(launcher.join("groups.toml").is_file());
    assert!(!launcher.join("groups.toml.tmp").exists());
}

#[test]
fn missing_file_loads_empty() {
    let launcher = tempfile::tempdir().unwrap();
    assert_eq!(Organization::load(launcher.path()), Organization::default());
}

#[test]
fn broken_file_loads_empty() {
    let launcher = tempfile::tempdir().unwrap();
    fs::write(launcher.path().join("groups.toml"), "garbage ][").unwrap();
    assert_eq!(Organization::load(launcher.path()), Organization::default());
}

#[test]
fn partial_file_loads_with_defaults_for_missing_keys() {
    let launcher = tempfile::tempdir().unwrap();
    fs::write(
        launcher.path().join("groups.toml"),
        "favorite_chats = [\"a\"]\n\n[[groups]]\nid = \"1\"\nname = \"x\"\nmembers = [\"b\"]\n",
    )
    .unwrap();
    let loaded = Organization::load(launcher.path());
    assert!(loaded.favorite_chats.contains("a"));
    assert_eq!(loaded.groups.len(), 1);
    assert!(!loaded.groups[0].is_favorite);
    assert_eq!(loaded.groups[0].members, to_ids(&["b"]));
}

#[test]
fn a_group_named_with_spaces_is_trimmed_and_reused() {
    let mut organization = Organization::default();
    let first = organization.move_to_group(&to_ids(&["a"]), " auth ");
    let second = organization.move_to_group(&to_ids(&["b"]), "auth");
    assert_eq!(first, second);
    assert_eq!(organization.groups.len(), 1);
    assert_eq!(organization.groups[0].name, "auth");
    assert_eq!(organization.groups[0].members, to_ids(&["a", "b"]));
}

#[test]
fn group_names_match_case_sensitively() {
    let mut organization = Organization::default();
    organization.move_to_group(&to_ids(&["a"]), "Auth");
    organization.move_to_group(&to_ids(&["b"]), "auth");
    assert_eq!(organization.groups.len(), 2);
}

#[test]
fn moving_a_chat_takes_it_out_of_its_old_group_and_drops_the_emptied_group() {
    let mut organization = Organization::default();
    organization.move_to_group(&to_ids(&["a"]), "old");
    organization.move_to_group(&to_ids(&["a"]), "new");
    assert_eq!(organization.groups.len(), 1);
    assert_eq!(organization.groups[0].name, "new");
    assert_eq!(organization.group_of("a").unwrap().name, "new");
}

#[test]
fn a_chat_is_never_in_two_groups() {
    let mut organization = Organization::default();
    organization.move_to_group(&to_ids(&["a", "b"]), "x");
    organization.move_to_group(&to_ids(&["a"]), "y");
    let appearances = organization
        .groups
        .iter()
        .flat_map(|group| group.members.iter())
        .filter(|member| member.as_str() == "a")
        .count();
    assert_eq!(appearances, 1);
    assert_eq!(read_members(&organization, "x"), to_ids(&["b"]));
    assert_eq!(read_members(&organization, "y"), to_ids(&["a"]));
}

#[test]
fn members_keep_insertion_order_without_duplicates() {
    let mut organization = Organization::default();
    organization.move_to_group(&to_ids(&["c", "a"]), "x");
    organization.move_to_group(&to_ids(&["a", "b", "c", "b"]), "x");
    assert_eq!(read_members(&organization, "x"), to_ids(&["c", "a", "b"]));
}

#[test]
fn removing_a_group_keeps_its_chats_favorites() {
    let mut organization = Organization::default();
    let group_id = organization.move_to_group(&to_ids(&["a", "b"]), "g");
    organization.toggle_favorite_chat("a");
    organization.remove_group(&group_id);
    assert!(organization.groups.is_empty());
    assert!(organization.favorite_chats.contains("a"));
}

#[test]
fn favoriting_a_group_leaves_its_members_alone() {
    let mut organization = Organization::default();
    let group_id = organization.move_to_group(&to_ids(&["a"]), "g");
    organization.toggle_favorite_group(&group_id);
    assert!(organization.groups[0].is_favorite);
    assert!(organization.favorite_chats.is_empty());
    organization.toggle_favorite_group(&group_id);
    assert!(!organization.groups[0].is_favorite);
}

#[test]
fn forget_missing_drops_unknown_ids_and_emptied_groups() {
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("gone");
    organization.toggle_favorite_chat("kept");
    organization.move_to_group(&to_ids(&["gone"]), "only gone");
    organization.move_to_group(&to_ids(&["kept", "gone2"]), "mixed");
    let known: HashSet<&str> = HashSet::from(["kept"]);
    organization.forget_missing(&known);
    assert_eq!(organization.favorite_chats.len(), 1);
    assert!(organization.favorite_chats.contains("kept"));
    assert_eq!(organization.groups.len(), 1);
    assert_eq!(read_members(&organization, "mixed"), to_ids(&["kept"]));
}

#[test]
fn a_taken_group_id_gets_a_counter_suffix() {
    let mut organization = Organization::default();
    organization.groups.push(Group {
        id: "1000".to_string(),
        name: "a".to_string(),
        members: to_ids(&["x"]),
        is_favorite: false,
    });
    organization.groups.push(Group {
        id: "1000-2".to_string(),
        name: "b".to_string(),
        members: to_ids(&["y"]),
        is_favorite: false,
    });
    assert_eq!(organization.unique_group_id("1000"), "1000-3");
    assert_eq!(organization.unique_group_id("2000"), "2000");
}

#[test]
fn toggling_a_chat_favorite_twice_clears_it() {
    let mut organization = Organization::default();
    organization.toggle_favorite_chat("a");
    organization.toggle_favorite_chat("a");
    assert_eq!(organization.favorite_chats, BTreeSet::new());
}

#[test]
fn renaming_a_group_trims_the_new_name() {
    let mut organization = Organization::default();
    let group_id = organization.move_to_group(&to_ids(&["a"]), "old");
    organization.rename_group(&group_id, "  new  ");
    assert_eq!(organization.groups[0].name, "new");
}

#[test]
fn groups_of_another_account_join_once() {
    let group = |name: &str, members: &[&str]| Group {
        id: name.to_string(),
        name: name.to_string(),
        members: members.iter().map(|id| id.to_string()).collect(),
        is_favorite: false,
    };
    let mut own = Organization {
        groups: vec![group("Shop", &["a"])],
        ..Organization::default()
    };
    let other = Organization {
        favorite_chats: ["b".to_string()].into(),
        groups: vec![group("Shop", &["a", "b"]), group("Game", &["c"])],
        ..Organization::default()
    };
    let launcher = std::path::Path::new("/work/launcher");
    own.join_once(launcher, other.clone());
    assert_eq!(
        own.groups,
        [group("Shop", &["a", "b"]), group("Game", &["c"])]
    );
    assert!(own.favorite_chats.contains("b"));
    own.groups.clear();
    own.join_once(launcher, other);
    assert!(own.groups.is_empty());
}
