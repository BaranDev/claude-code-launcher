use std::sync::mpsc;
use std::time::Duration;

use super::loading::{describe_progress, list_tips, pick_tip, poll_chats};
use crate::chats::Chat;

fn sample_chat() -> Chat {
    Chat {
        id: "a".to_string(),
        dir: "/x".to_string(),
        leaf: "x".to_string(),
        ts_ms: 0,
        title: "first".to_string(),
        branch: None,
        model: None,
        size: 0,
        count: 0,
        prompts: Vec::new(),
        prompts_lower: Vec::new(),
        transcript: std::path::PathBuf::new(),
        ..Chat::default()
    }
}

#[test]
fn progress_line_groups_thousands() {
    assert_eq!(describe_progress(840, 2310), "indexing 840 / 2,310 chats");
    assert_eq!(
        describe_progress(1_000_000, 1_000_000),
        "indexing 1,000,000 / 1,000,000 chats"
    );
}

#[test]
fn progress_line_says_loading_before_a_total_is_known() {
    assert_eq!(describe_progress(0, 0), "loading chats");
}

#[test]
fn tip_changes_every_four_seconds_and_wraps() {
    let tips = list_tips();
    assert_eq!(pick_tip(Duration::from_secs(0)), tips[0]);
    assert_eq!(pick_tip(Duration::from_millis(3999)), tips[0]);
    assert_eq!(pick_tip(Duration::from_secs(4)), tips[1]);
    assert_eq!(
        pick_tip(Duration::from_secs(4 * tips.len() as u64)),
        tips[0]
    );
}

#[test]
fn every_tip_follows_the_prose_rules() {
    for tip in list_tips() {
        assert!(!tip.contains(';'), "{tip}");
        assert!(!tip.contains(':'), "{tip}");
        assert!(!tip.contains('\u{2014}'), "{tip}");
    }
}

#[test]
fn poll_chats_waits_then_returns_what_arrived() {
    let (sender, receiver) = mpsc::channel();
    assert!(poll_chats(&receiver).is_none());
    sender.send(vec![sample_chat()]).unwrap();
    assert_eq!(poll_chats(&receiver).map(|chats| chats.len()), Some(1));
}

#[test]
fn poll_chats_gives_empty_when_the_loader_is_gone() {
    let (sender, receiver) = mpsc::channel::<Vec<Chat>>();
    drop(sender);
    assert_eq!(poll_chats(&receiver).map(|chats| chats.len()), Some(0));
}
