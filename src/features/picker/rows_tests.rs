use std::collections::BTreeSet;

use super::rows::{ListRow, build_chat_rows};
use crate::chats::Chat;
use crate::features::picker::tests::chat;
use crate::organize::{Group, Organization};
use crate::search::{Hit, Via};

fn timed_chat(title: &str, ts_ms: i64) -> Chat {
    let mut item = chat(title, "/work/app", &[]);
    item.ts_ms = ts_ms;
    item
}

fn hits_for(chats: &[Chat]) -> Vec<Hit> {
    (0..chats.len())
        .map(|index| Hit {
            index,
            via: Via::Name,
        })
        .collect()
}

fn group_of(id: &str, members: &[&Chat], is_favorite: bool) -> Group {
    Group {
        id: id.to_string(),
        name: id.to_string(),
        members: members.iter().map(|item| item.id.clone()).collect(),
        is_favorite,
    }
}

fn organization_with(groups: Vec<Group>, favorites: &[&Chat]) -> Organization {
    Organization {
        favorite_chats: favorites.iter().map(|item| item.id.clone()).collect(),
        groups,
        ..Organization::default()
    }
}

fn no_open() -> BTreeSet<String> {
    BTreeSet::new()
}

fn open_with(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn chat_row(hit: usize, depth: usize) -> ListRow {
    ListRow::Chat { hit, depth }
}

fn group_row(id: &str, is_open: bool) -> ListRow {
    ListRow::Group {
        group_id: id.to_string(),
        is_open,
    }
}

#[test]
fn favorites_come_first() {
    let chats = vec![
        timed_chat("alpha", 300),
        timed_chat("beta", 200),
        timed_chat("gamma", 100),
    ];
    let organization = organization_with(Vec::new(), &[&chats[2]]);
    let rows = build_chat_rows(&hits_for(&chats), &chats, &organization, &no_open(), false);
    assert_eq!(rows, vec![chat_row(2, 0), chat_row(0, 0), chat_row(1, 0)]);
}

#[test]
fn closed_group_hides_its_members() {
    let chats = vec![
        timed_chat("alpha", 300),
        timed_chat("beta", 200),
        timed_chat("gamma", 100),
    ];
    let organization =
        organization_with(vec![group_of("pair", &[&chats[1], &chats[2]], false)], &[]);
    let rows = build_chat_rows(&hits_for(&chats), &chats, &organization, &no_open(), false);
    assert_eq!(rows, vec![chat_row(0, 0), group_row("pair", false)]);
}

#[test]
fn open_group_lists_members_indented_favorite_first() {
    let chats = vec![
        timed_chat("alpha", 300),
        timed_chat("beta", 200),
        timed_chat("gamma", 100),
    ];
    let organization = organization_with(
        vec![group_of("pair", &[&chats[1], &chats[2]], false)],
        &[&chats[2]],
    );
    let rows = build_chat_rows(
        &hits_for(&chats),
        &chats,
        &organization,
        &open_with(&["pair"]),
        false,
    );
    assert_eq!(
        rows,
        vec![
            chat_row(0, 0),
            group_row("pair", true),
            chat_row(2, 1),
            chat_row(1, 1),
        ]
    );
}

#[test]
fn search_is_flat_and_includes_closed_group_members() {
    let chats = vec![
        timed_chat("alpha", 300),
        timed_chat("beta", 200),
        timed_chat("gamma", 100),
    ];
    let organization =
        organization_with(vec![group_of("pair", &[&chats[1], &chats[2]], false)], &[]);
    let rows = build_chat_rows(&hits_for(&chats), &chats, &organization, &no_open(), true);
    assert_eq!(rows, vec![chat_row(0, 0), chat_row(1, 0), chat_row(2, 0)]);
}

#[test]
fn group_row_follows_its_newest_member() {
    let chats = vec![
        timed_chat("solo new", 400),
        timed_chat("member old", 100),
        timed_chat("member new", 300),
        timed_chat("solo old", 200),
    ];
    let organization =
        organization_with(vec![group_of("pair", &[&chats[1], &chats[2]], false)], &[]);
    let rows = build_chat_rows(&hits_for(&chats), &chats, &organization, &no_open(), false);
    assert_eq!(
        rows,
        vec![chat_row(0, 0), group_row("pair", false), chat_row(3, 0)]
    );
}

#[test]
fn group_without_visible_members_is_left_out() {
    let chats = vec![timed_chat("alpha", 300)];
    let stranger = timed_chat("stranger", 100);
    let organization = organization_with(vec![group_of("ghost", &[&stranger], false)], &[]);
    let rows = build_chat_rows(&hits_for(&chats), &chats, &organization, &no_open(), false);
    assert_eq!(rows, vec![chat_row(0, 0)]);
}
