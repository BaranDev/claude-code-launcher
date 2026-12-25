use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::rows::{ListRow, RowKey};
use super::{Action, Picker};
use crate::chats::Chat;
use crate::log::log_event;
use crate::search::Hit;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerView {
    #[default]
    Chats,
    Directory,
    SavedTabs,
}

#[derive(Clone, Copy)]
struct DirChat {
    hit: usize,
    ts_ms: i64,
}

struct DirNode {
    sep: char,
    children: BTreeMap<String, DirNode>,
    chats: Vec<DirChat>,
}

impl DirNode {
    fn new(sep: char) -> DirNode {
        DirNode {
            sep,
            children: BTreeMap::new(),
            chats: Vec::new(),
        }
    }
}

struct Branch<'a> {
    key: String,
    label: String,
    node: &'a DirNode,
    count: usize,
    newest_ms: i64,
}

pub fn build_directory_rows(
    hits: &[Hit],
    chats: &[Chat],
    open_branches: &BTreeSet<String>,
) -> Vec<ListRow> {
    build_tree_rows(hits, chats, &|key: &str| open_branches.contains(key))
}

pub(super) fn build_tree_rows(
    hits: &[Hit],
    chats: &[Chat],
    is_open: &dyn Fn(&str) -> bool,
) -> Vec<ListRow> {
    let root = build_tree(hits, chats);
    let mut rows = Vec::new();
    for branch in child_branches(&root, "") {
        push_branch_rows(&branch, 0, is_open, &mut rows);
    }
    push_chat_rows(&root, 0, &mut rows);
    rows
}

pub(super) fn branch_key_of(segments: &[String]) -> String {
    segments.join("/")
}

pub(super) fn split_segments(dir: &str) -> Vec<String> {
    let mut segments: Vec<String> = dir
        .split(is_separator)
        .filter(|segment| !segment.is_empty())
        .map(str::to_string)
        .collect();
    let leading = dir.chars().next().filter(|&letter| is_separator(letter));
    if let (Some(letter), Some(first)) = (leading, segments.first_mut()) {
        first.insert(0, letter);
    }
    segments
}

fn is_separator(letter: char) -> bool {
    matches!(letter, '\\' | '/')
}

fn find_separator(dir: &str) -> char {
    dir.chars()
        .find(|&letter| is_separator(letter))
        .unwrap_or('/')
}

fn build_tree(hits: &[Hit], chats: &[Chat]) -> DirNode {
    let mut root = DirNode::new('/');
    hits.iter()
        .enumerate()
        .filter_map(|(hit, found)| chats.get(found.index).map(|chat| (hit, chat)))
        .for_each(|(hit, chat)| insert_chat(&mut root, chat, hit));
    root
}

fn insert_chat(root: &mut DirNode, chat: &Chat, hit: usize) {
    let sep = find_separator(&chat.dir);
    let mut node = root;
    for segment in split_segments(&chat.dir) {
        node = node
            .children
            .entry(segment)
            .or_insert_with(|| DirNode::new(sep));
    }
    node.chats.push(DirChat {
        hit,
        ts_ms: chat.ts_ms,
    });
}

fn count_below(node: &DirNode) -> usize {
    node.chats.len() + node.children.values().map(count_below).sum::<usize>()
}

fn newest_below(node: &DirNode) -> i64 {
    let own = node.chats.iter().map(|chat| chat.ts_ms);
    let below = node.children.values().map(newest_below);
    own.chain(below).max().unwrap_or(i64::MIN)
}

fn join_key(parent: &str, segment: &str) -> String {
    match parent.is_empty() {
        true => segment.to_string(),
        false => format!("{parent}/{segment}"),
    }
}

fn join_label(label: &str, sep: char, segment: &str) -> String {
    format!("{label}{sep}{segment}")
}

fn find_lone_child(node: &DirNode) -> Option<(&String, &DirNode)> {
    if !node.chats.is_empty() || node.children.len() != 1 {
        return None;
    }
    node.children.iter().next()
}

fn collapse_chain(
    mut key: String,
    mut label: String,
    mut node: &DirNode,
) -> (String, String, &DirNode) {
    while let Some((segment, child)) = find_lone_child(node) {
        key = join_key(&key, segment);
        label = join_label(&label, child.sep, segment);
        node = child;
    }
    (key, label, node)
}

fn build_branch<'a>(parent_key: &str, segment: &str, child: &'a DirNode) -> Branch<'a> {
    let key = join_key(parent_key, segment);
    let (key, label, node) = collapse_chain(key, segment.to_string(), child);
    Branch {
        key,
        label,
        node,
        count: count_below(node),
        newest_ms: newest_below(node),
    }
}

fn child_branches<'a>(node: &'a DirNode, parent_key: &str) -> Vec<Branch<'a>> {
    let mut branches: Vec<Branch<'a>> = node
        .children
        .iter()
        .map(|(segment, child)| build_branch(parent_key, segment, child))
        .collect();
    branches.sort_by(|left, right| {
        right
            .newest_ms
            .cmp(&left.newest_ms)
            .then_with(|| left.key.cmp(&right.key))
    });
    branches
}

fn push_branch_rows(
    branch: &Branch,
    depth: usize,
    is_open: &dyn Fn(&str) -> bool,
    rows: &mut Vec<ListRow>,
) {
    let is_branch_open = is_open(&branch.key);
    rows.push(ListRow::Branch {
        key: branch.key.clone(),
        label: branch.label.clone(),
        depth,
        is_open: is_branch_open,
        count: branch.count,
    });
    if !is_branch_open {
        return;
    }
    for child in child_branches(branch.node, &branch.key) {
        push_branch_rows(&child, depth + 1, is_open, rows);
    }
    push_chat_rows(branch.node, depth + 1, rows);
}

fn push_chat_rows(node: &DirNode, depth: usize, rows: &mut Vec<ListRow>) {
    let mut chats = node.chats.clone();
    chats.sort_by_key(|chat| Reverse(chat.ts_ms));
    rows.extend(chats.into_iter().map(|chat| ListRow::Chat {
        hit: chat.hit,
        depth,
    }));
}

impl Picker {
    pub(super) fn is_directory_view(&self) -> bool {
        self.view == PickerView::Directory
    }

    pub(super) fn current_view(&self) -> PickerView {
        self.view
    }

    pub(super) fn show_view(&mut self, view: PickerView, chats: &[Chat]) -> Action {
        match self.view == view {
            true => Action::None,
            false => self.switch_view(view, chats),
        }
    }

    pub(super) fn directory_rows(&self, chats: &[Chat]) -> Vec<ListRow> {
        match self.is_searching() {
            true => build_tree_rows(&self.hits, chats, &|_: &str| true),
            false => build_directory_rows(&self.hits, chats, &self.open_branches),
        }
    }

    pub(super) fn show_next_view(&mut self, chats: &[Chat]) -> Action {
        let next = match self.view {
            PickerView::Chats => PickerView::Directory,
            PickerView::Directory if self.has_saved_tabs => PickerView::SavedTabs,
            PickerView::Directory | PickerView::SavedTabs => PickerView::Chats,
        };
        self.switch_view(next, chats)
    }

    pub(super) fn switch_view(&mut self, view: PickerView, chats: &[Chat]) -> Action {
        self.clear_selection();
        let anchor = self.selected_key(chats);
        self.view = view;
        if self.is_directory_view() {
            self.open_anchor_branches(anchor.as_ref(), chats);
        }
        let shown_view = match view {
            PickerView::Chats => "chats",
            PickerView::Directory => "directory",
            PickerView::SavedTabs => "saved tabs",
        };
        log_event(&self.launcher_dir, &format!("view {shown_view}"));
        self.refresh_rows(chats, anchor);
        if self.is_saved_view() {
            self.selected = 0;
        }
        Action::Redraw
    }

    fn open_anchor_branches(&mut self, anchor: Option<&RowKey>, chats: &[Chat]) {
        let Some(RowKey::Chat(id)) = anchor else {
            return;
        };
        let Some(chat) = chats.iter().find(|chat| &chat.id == id) else {
            return;
        };
        let segments = split_segments(&chat.dir);
        for end in 1..=segments.len() {
            self.open_branches.insert(branch_key_of(&segments[..end]));
        }
    }

    pub(super) fn toggle_open_branch(&mut self, key: &str, chats: &[Chat]) -> Action {
        if !self.open_branches.remove(key) {
            self.open_branches.insert(key.to_string());
        }
        self.refresh_rows(chats, Some(RowKey::Branch(key.to_string())));
        Action::Redraw
    }
}
