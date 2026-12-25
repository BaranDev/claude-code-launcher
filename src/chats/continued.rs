use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

use super::{Chat, UNTITLED, is_safe_chat_id};

pub(super) fn find_continued_id(tail: &str) -> Option<String> {
    for line in tail.lines().rev() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match value["type"].as_str() {
            Some("continued-in") => {
                let id = value["continuedInSessionId"].as_str();
                return id.filter(|id| is_safe_chat_id(id)).map(str::to_string);
            }
            Some("user" | "assistant") => return None,
            _ => {}
        }
    }
    None
}

fn find_newest_id<'a>(
    id: &'a str,
    links: &'a HashMap<String, String>,
    transcripts: &HashMap<String, PathBuf>,
) -> &'a str {
    let mut newest = id;
    for _ in 0..links.len() {
        let next = links
            .get(newest)
            .filter(|next| transcripts.contains_key(*next));
        let Some(next) = next else {
            return newest;
        };
        newest = next;
    }
    newest
}

pub(super) fn merge_into(newest: &mut Chat, older: Chat) {
    newest.prompts.extend(older.prompts);
    newest.prompts_lower.extend(older.prompts_lower);
    newest.count += older.count;
    newest.ts_ms = newest.ts_ms.max(older.ts_ms);
    if newest.dir.is_empty() {
        newest.dir = older.dir;
        newest.leaf = older.leaf;
    }
    if newest.title == UNTITLED {
        newest.title = older.title;
    }
    newest.previous_ids.push(older.id);
    newest.previous_ids.extend(older.previous_ids);
    newest.previous_transcripts.push(older.transcript);
    newest
        .previous_transcripts
        .extend(older.previous_transcripts);
}

pub(super) fn merge_continued_chats(
    chats: Vec<Chat>,
    links: &HashMap<String, String>,
    transcripts: &HashMap<String, PathBuf>,
    build_missing: &dyn Fn(&str) -> Option<Chat>,
) -> Vec<Chat> {
    let (mut kept, moved): (Vec<Chat>, Vec<Chat>) = chats
        .into_iter()
        .partition(|chat| find_newest_id(&chat.id, links, transcripts) == chat.id);
    for older in moved {
        let newest_id = find_newest_id(&older.id, links, transcripts).to_string();
        if let Some(newest) = kept.iter_mut().find(|chat| chat.id == newest_id) {
            merge_into(newest, older);
            continue;
        }
        let Some(mut newest) = build_missing(&newest_id) else {
            kept.push(older);
            continue;
        };
        merge_into(&mut newest, older);
        kept.push(newest);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = r#"{"type":"continued-in","sessionId":"a","continuedInSessionId":"b"}"#;

    fn chat(id: &str, title: &str, ts_ms: i64) -> Chat {
        Chat {
            id: id.to_string(),
            title: title.to_string(),
            dir: "D:\\work".to_string(),
            ts_ms,
            count: 1,
            prompts: vec![format!("typed in {id}")],
            ..Chat::default()
        }
    }

    fn link(from: &str, to: &str) -> HashMap<String, String> {
        HashMap::from([(from.to_string(), to.to_string())])
    }

    fn files(ids: &[&str]) -> HashMap<String, PathBuf> {
        ids.iter()
            .map(|id| (id.to_string(), PathBuf::from(id)))
            .collect()
    }

    #[test]
    fn a_link_counts_only_when_nothing_was_said_after_it() {
        let ended = format!("{{\"type\":\"assistant\"}}\n{LINK}\n{{\"type\":\"custom-title\"}}\n");
        assert_eq!(find_continued_id(&ended).as_deref(), Some("b"));
        let used_again = format!("{LINK}\n{{\"type\":\"user\"}}\n");
        assert_eq!(find_continued_id(&used_again), None);
        assert_eq!(find_continued_id("{\"type\":\"user\"}\n"), None);
    }

    #[test]
    fn the_older_part_is_folded_into_the_newest_chat() {
        let chats = vec![chat("a", "Fix login", 10), chat("b", UNTITLED, 20)];
        let merged = merge_continued_chats(chats, &link("a", "b"), &files(&["a", "b"]), &|_| None);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, "b");
        assert_eq!(merged[0].title, "Fix login");
        assert_eq!(merged[0].prompts, vec!["typed in b", "typed in a"]);
        assert_eq!(merged[0].previous_ids, vec!["a"]);
        assert_eq!((merged[0].count, merged[0].ts_ms), (2, 20));
    }

    #[test]
    fn a_newest_part_without_history_is_built_from_its_file() {
        let chats = vec![chat("a", "Fix login", 10)];
        let build = |id: &str| {
            Some(Chat {
                id: id.to_string(),
                title: UNTITLED.to_string(),
                ..Chat::default()
            })
        };
        let merged = merge_continued_chats(chats, &link("a", "b"), &files(&["a", "b"]), &build);
        assert_eq!(merged[0].id, "b");
        assert_eq!(merged[0].dir, "D:\\work");
        assert_eq!(merged[0].title, "Fix login");
    }

    #[test]
    fn a_missing_newest_file_keeps_the_older_chat() {
        let chats = vec![chat("a", "Fix login", 10)];
        let merged = merge_continued_chats(chats, &link("a", "b"), &files(&["a"]), &|_| None);
        assert_eq!(merged[0].id, "a");
    }

    #[test]
    fn links_in_a_circle_do_not_hang() {
        let mut links = link("a", "b");
        links.insert("b".to_string(), "a".to_string());
        let chats = vec![chat("a", "one", 1), chat("b", "two", 2)];
        let merged = merge_continued_chats(chats, &links, &files(&["a", "b"]), &|_| None);
        assert!(!merged.is_empty());
    }
}
