use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};

use crate::chats::Chat;
use crate::organize::{Group, Organization};
use crate::search::Hit;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListRow {
    Chat {
        hit: usize,
        depth: usize,
    },
    Group {
        group_id: String,
        is_open: bool,
    },
    Branch {
        key: String,
        label: String,
        depth: usize,
        is_open: bool,
        count: usize,
    },
    TabSet {
        name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKey {
    Chat(String),
    Group(String),
    Branch(String),
    TabSet(String),
}

struct Block {
    is_favorite: bool,
    last_ms: i64,
    entry: Entry,
}

enum Entry {
    Solo(usize),
    Group { id: String, members: Vec<usize> },
}

pub fn flat_chat_rows(count: usize) -> Vec<ListRow> {
    (0..count)
        .map(|hit| ListRow::Chat { hit, depth: 0 })
        .collect()
}

pub fn build_chat_rows(
    hits: &[Hit],
    chats: &[Chat],
    organization: &Organization,
    open_groups: &BTreeSet<String>,
    is_searching: bool,
) -> Vec<ListRow> {
    if is_searching {
        return flat_chat_rows(hits.len());
    }
    let grouped: HashSet<&str> = organization
        .groups
        .iter()
        .flat_map(|group| group.members.iter().map(String::as_str))
        .collect();
    let mut blocks: Vec<Block> = (0..hits.len())
        .filter_map(|position| build_solo_block(position, hits, chats, organization, &grouped))
        .collect();
    blocks.extend(
        organization
            .groups
            .iter()
            .filter_map(|group| build_group_block(group, hits, chats, organization)),
    );
    blocks.sort_by_key(|block| (!block.is_favorite, Reverse(block.last_ms)));
    blocks
        .into_iter()
        .flat_map(|block| build_block_rows(block, open_groups))
        .collect()
}

fn find_chat_at<'a>(hits: &[Hit], chats: &'a [Chat], position: usize) -> Option<&'a Chat> {
    chats.get(hits.get(position)?.index)
}

fn build_solo_block(
    position: usize,
    hits: &[Hit],
    chats: &[Chat],
    organization: &Organization,
    grouped: &HashSet<&str>,
) -> Option<Block> {
    let chat = find_chat_at(hits, chats, position)?;
    if grouped.contains(chat.id.as_str()) {
        return None;
    }
    Some(Block {
        is_favorite: organization.favorite_chats.contains(&chat.id),
        last_ms: chat.ts_ms,
        entry: Entry::Solo(position),
    })
}

fn build_group_block(
    group: &Group,
    hits: &[Hit],
    chats: &[Chat],
    organization: &Organization,
) -> Option<Block> {
    let members = find_member_positions(group, hits, chats, organization);
    let last_ms = members
        .iter()
        .filter_map(|&position| find_chat_at(hits, chats, position))
        .map(|chat| chat.ts_ms)
        .max()?;
    Some(Block {
        is_favorite: group.is_favorite,
        last_ms,
        entry: Entry::Group {
            id: group.id.clone(),
            members,
        },
    })
}

fn find_member_positions(
    group: &Group,
    hits: &[Hit],
    chats: &[Chat],
    organization: &Organization,
) -> Vec<usize> {
    let member_ids: HashSet<&str> = group.members.iter().map(String::as_str).collect();
    let mut members: Vec<(usize, (bool, Reverse<i64>))> = (0..hits.len())
        .filter_map(|position| {
            let chat = find_chat_at(hits, chats, position)?;
            member_ids.contains(chat.id.as_str()).then(|| {
                let order = (
                    !organization.favorite_chats.contains(&chat.id),
                    Reverse(chat.ts_ms),
                );
                (position, order)
            })
        })
        .collect();
    members.sort_by_key(|&(_, order)| order);
    members.into_iter().map(|(position, _)| position).collect()
}

fn build_block_rows(block: Block, open_groups: &BTreeSet<String>) -> Vec<ListRow> {
    match block.entry {
        Entry::Solo(position) => vec![ListRow::Chat {
            hit: position,
            depth: 0,
        }],
        Entry::Group { id, members } => {
            let is_open = open_groups.contains(&id);
            let mut rows = vec![ListRow::Group {
                group_id: id,
                is_open,
            }];
            if is_open {
                rows.extend(
                    members
                        .into_iter()
                        .map(|hit| ListRow::Chat { hit, depth: 1 }),
                );
            }
            rows
        }
    }
}
