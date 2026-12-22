use std::ffi::OsStr;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use super::Chat;
use crate::account::claude_cli::ask_claude;

fn parse_open_ids(json: &[u8]) -> Option<Vec<String>> {
    let sessions: Vec<Value> = serde_json::from_slice(json).ok()?;
    Some(
        sessions
            .iter()
            .filter_map(|session| session["sessionId"].as_str())
            .map(str::to_string)
            .collect(),
    )
}

fn list_open_ids(search_path: &OsStr) -> Option<Vec<String>> {
    let (sender, receiver) = mpsc::channel();
    let search_path = search_path.to_owned();
    thread::spawn(move || {
        let _ = sender.send(ask_claude(&search_path, &["agents", "--json"]));
    });
    let output = receiver.recv_timeout(Duration::from_secs(4)).ok()??;
    output.status.success().then_some(())?;
    parse_open_ids(&output.stdout)
}

fn is_open_in(open_ids: Option<&[String]>, chat: &Chat, now_ms: i64) -> bool {
    match open_ids {
        Some(ids) => [&chat.id]
            .into_iter()
            .chain(&chat.previous_ids)
            .chain(&chat.continued_in)
            .any(|id| ids.contains(id)),
        None => now_ms - chat.modified_ms < 10 * 60 * 1000,
    }
}

pub fn is_chat_open(chat: &Chat, now_ms: i64) -> bool {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    is_open_in(list_open_ids(&search_path).as_deref(), chat, now_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str, modified_ms: i64) -> Chat {
        Chat {
            id: id.to_string(),
            modified_ms,
            ..Chat::default()
        }
    }

    #[test]
    fn open_ids_are_read_and_sessions_without_one_are_skipped() {
        let json = br#"[{"kind":"interactive","sessionId":"a"},{"kind":"background"}]"#;
        assert_eq!(parse_open_ids(json), Some(vec!["a".to_string()]));
        assert_eq!(parse_open_ids(b"error: unknown command"), None);
    }

    #[test]
    fn a_listed_chat_is_open_and_an_old_unlisted_one_is_not() {
        let ids = vec!["a".to_string()];
        assert!(is_open_in(Some(&ids), &chat("a", 0), i64::MAX));
        assert!(!is_open_in(Some(&ids), &chat("b", 99), 100));
    }

    #[test]
    fn a_chat_still_working_in_the_background_is_open() {
        let ids = vec!["b".to_string()];
        let waiting = Chat {
            continued_in: Some("b".to_string()),
            ..chat("a", 0)
        };
        assert!(is_open_in(Some(&ids), &waiting, i64::MAX));
        let older_part_open = Chat {
            previous_ids: vec!["b".to_string()],
            ..chat("c", 0)
        };
        assert!(is_open_in(Some(&ids), &older_part_open, i64::MAX));
    }

    #[test]
    fn without_a_list_a_chat_used_minutes_ago_counts_as_open() {
        assert!(is_open_in(None, &chat("a", 0), 9 * 60 * 1000));
        assert!(!is_open_in(None, &chat("a", 0), 11 * 60 * 1000));
    }

    #[test]
    fn no_claude_on_the_path_gives_no_list() {
        assert_eq!(list_open_ids(OsStr::new("/nowhere/at/all")), None);
    }
}
