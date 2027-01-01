use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{find_newest_copy, merge_accounts, restore_copies, trash_copies};
use crate::chats::Chat;

fn chat(id: &str, modified_ms: i64, prompt: &str) -> Chat {
    Chat {
        id: id.to_string(),
        title: prompt.to_string(),
        dir: "/shop".to_string(),
        modified_ms,
        ts_ms: modified_ms,
        count: 1,
        prompts: vec![prompt.to_string()],
        prompts_lower: vec![prompt.to_string()],
        transcript: PathBuf::from(format!("/{modified_ms}/projects/shop/{id}.jsonl")),
        ..Chat::default()
    }
}

fn write_copy(account: &Path, id: &str, text: &str, age_s: u64) -> PathBuf {
    let folder = account.join("projects").join("shop");
    fs::create_dir_all(&folder).unwrap();
    let transcript = folder.join(format!("{id}.jsonl"));
    fs::write(&transcript, text).unwrap();
    let file = fs::File::options().append(true).open(&transcript).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(age_s))
        .unwrap();
    transcript
}

#[test]
fn a_chat_used_in_two_accounts_is_listed_once_with_everything_typed_in_both() {
    let first = vec![chat("a", 10, "build the shop"), chat("only-here", 5, "old")];
    let second = vec![chat("a", 20, "now the cart")];
    let all = merge_accounts(vec![second, first]);
    let ids: Vec<&str> = all.iter().map(|chat| chat.id.as_str()).collect();
    assert_eq!(ids, ["a", "only-here"]);
    assert_eq!(all[0].title, "build the shop");
    assert_eq!(all[0].prompts, ["now the cart", "build the shop"]);
    assert_eq!(all[0].count, 2);
    assert!(all[0].transcript.starts_with("/20"));
}

#[test]
fn a_chat_that_went_on_under_a_new_id_in_another_account_is_listed_once() {
    let older = Chat {
        continued_in: Some("b".to_string()),
        ..chat("a", 10, "start")
    };
    let all = merge_accounts(vec![vec![older], vec![chat("b", 20, "more")]]);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, "b");
    assert_eq!(all[0].previous_ids, ["a"]);
}

#[test]
fn one_account_keeps_its_list_as_it_is() {
    let own = vec![chat("a", 1, "one"), chat("b", 2, "two")];
    let ids: Vec<String> = merge_accounts(vec![own])
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn deleting_takes_every_copy_and_restoring_brings_every_copy_back() {
    let home = tempfile::tempdir().unwrap();
    let (main, work) = (home.path().join("main"), home.path().join("work"));
    let launcher_dirs = [main.join("launcher"), work.join("launcher")];
    let newest = write_copy(&main, "a", "one two", 1);
    let older = write_copy(&work, "a", "one", 50);
    let shown = Chat {
        transcript: newest.clone(),
        ..chat("a", 10, "start")
    };
    trash_copies(&launcher_dirs, &shown, 5).unwrap();
    assert!(!newest.exists() && !older.exists());
    restore_copies(&launcher_dirs, &shown).unwrap();
    assert_eq!(fs::read_to_string(&newest).unwrap(), "one two");
    assert_eq!(fs::read_to_string(&older).unwrap(), "one");
    assert!(restore_copies(&launcher_dirs, &shown).is_err());
}

#[test]
fn a_chat_that_cannot_be_deleted_everywhere_stays_everywhere() {
    let home = tempfile::tempdir().unwrap();
    let (main, work) = (home.path().join("main"), home.path().join("work"));
    let launcher_dirs = [main.join("launcher"), work.join("launcher")];
    let newest = write_copy(&main, "a", "one two", 1);
    let older = write_copy(&work, "a", "one", 50);
    let blocked = work.join("launcher").join("trash").join("a");
    fs::create_dir_all(&blocked).unwrap();
    fs::write(blocked.join("a.jsonl"), "deleted before").unwrap();
    let shown = Chat {
        transcript: newest.clone(),
        ..chat("a", 10, "start")
    };
    assert!(trash_copies(&launcher_dirs, &shown, 5).is_err());
    assert!(newest.exists() && older.exists());
}

#[test]
fn the_newest_copy_wins_and_the_open_account_wins_a_tie() {
    let home = tempfile::tempdir().unwrap();
    let (main, work) = (home.path().join("main"), home.path().join("work"));
    let launcher_dirs = [main.join("launcher"), work.join("launcher")];
    write_copy(&main, "a", "one", 50);
    let newer = write_copy(&work, "a", "one two", 1);
    let (owner, found) = find_newest_copy(&launcher_dirs, "a").unwrap();
    assert_eq!((owner, found), (&launcher_dirs[1], newer.clone()));
    let own = main.join("projects/shop/a.jsonl");
    fs::write(&own, "one two").unwrap();
    let time = fs::metadata(&newer).unwrap().modified().unwrap();
    let file = fs::File::options().append(true).open(&own).unwrap();
    file.set_modified(time).unwrap();
    assert_eq!(
        find_newest_copy(&launcher_dirs, "a").unwrap().0,
        &launcher_dirs[0]
    );
    assert!(find_newest_copy(&launcher_dirs, "missing").is_none());
}
