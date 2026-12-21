pub mod scopes;

use std::cmp::Reverse;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::chats::Chat;
use crate::text;
use scopes::{SCOPES, ScopeKind, find_scope};

#[derive(Clone, Debug)]
pub struct Query {
    pub words: Vec<String>,
    pub text: String,
    pub names: bool,
    pub prompts: bool,
    pub folders: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Name,
    Prompt(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub index: usize,
    pub via: Via,
}

pub struct Searcher {
    matcher: Matcher,
    label: String,
    folded: String,
    label_chars: Vec<char>,
}

pub fn parse_query(q: &str) -> Query {
    let mut has_name_token = false;
    let mut has_prompt_token = false;
    let mut has_folder_token = false;
    let mut kept: Vec<&str> = Vec::new();
    for word in q.split_whitespace() {
        match find_scope(word).map(|scope| scope.kind) {
            Some(ScopeKind::Name) => has_name_token = true,
            Some(ScopeKind::Prompt) => has_prompt_token = true,
            Some(ScopeKind::Folder) => has_folder_token = true,
            None => kept.push(word),
        }
    }
    let text = kept.join(" ");
    let words = text.split_whitespace().map(text::fold_case).collect();
    Query {
        words,
        text,
        names: has_name_token || !has_prompt_token,
        prompts: has_prompt_token,
        folders: has_folder_token,
    }
}

impl Query {
    pub fn enables(&self, kind: ScopeKind) -> bool {
        match kind {
            ScopeKind::Folder => self.folders,
            ScopeKind::Name => self.names && !self.folders,
            ScopeKind::Prompt => self.prompts && !self.folders,
        }
    }
}

pub fn scope_line(q: &Query) -> String {
    scope_line_with(q, "·")
}

pub fn scope_line_with(q: &Query, separator: &str) -> String {
    let labels: Vec<String> = SCOPES
        .iter()
        .filter(|scope| q.enables(scope.kind))
        .map(|scope| format!("{} enabled", scope.label))
        .collect();
    labels.join(&format!(" {separator} "))
}

fn find_matching_prompt(chat: &Chat, words: &[String]) -> Option<usize> {
    chat.prompts_lower
        .iter()
        .position(|prompt| words.iter().all(|word| prompt.contains(word.as_str())))
}

fn list_unit_starts(label: &str, is_grapheme_haystack: bool) -> Vec<usize> {
    if is_grapheme_haystack {
        return label
            .chars()
            .enumerate()
            .filter(|(index, glyph)| *index == 0 || text::char_width(*glyph) > 0)
            .map(|(index, _)| index)
            .collect();
    }
    label
        .chars()
        .enumerate()
        .flat_map(|(index, glyph)| std::iter::repeat_n(index, glyph.len_utf8()))
        .collect()
}

fn extend_over_marks(label: &str, starts: impl Iterator<Item = usize>) -> Vec<usize> {
    let glyphs: Vec<char> = label.chars().collect();
    let mut letters = Vec::new();
    for start in starts {
        letters.push(start);
        letters
            .extend((start + 1..glyphs.len()).take_while(|&at| text::char_width(glyphs[at]) == 0));
    }
    letters.sort_unstable();
    letters.dedup();
    letters
}

fn build_name_pattern(text: &str) -> Pattern {
    Pattern::new(
        text,
        CaseMatching::Smart,
        Normalization::Smart,
        AtomKind::Fuzzy,
    )
}

impl Default for Searcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Searcher {
    pub fn new() -> Searcher {
        Searcher {
            matcher: Matcher::new(Config::DEFAULT),
            label: String::new(),
            folded: String::new(),
            label_chars: Vec::new(),
        }
    }

    pub fn search(&mut self, chats: &[Chat], q: &Query) -> Vec<Hit> {
        if q.text.is_empty() {
            return (0..chats.len())
                .map(|index| Hit {
                    index,
                    via: Via::Name,
                })
                .collect();
        }
        let pattern = build_name_pattern(&text::fold_case(&q.text));
        let mut name_hits: Vec<(u32, usize)> = Vec::new();
        let mut prompt_hits: Vec<Hit> = Vec::new();
        for (index, chat) in chats.iter().enumerate() {
            if let Some(score) = self.score_name(&pattern, chat, q.names) {
                name_hits.push((score, index));
                continue;
            }
            if !q.prompts {
                continue;
            }
            if let Some(position) = find_matching_prompt(chat, &q.words) {
                prompt_hits.push(Hit {
                    index,
                    via: Via::Prompt(position),
                });
            }
        }
        name_hits.sort_by_key(|&(score, index)| (Reverse(score), index));
        let mut hits: Vec<Hit> = name_hits
            .into_iter()
            .map(|(_, index)| Hit {
                index,
                via: Via::Name,
            })
            .collect();
        hits.extend(prompt_hits);
        hits
    }

    fn score_name(&mut self, pattern: &Pattern, chat: &Chat, names_enabled: bool) -> Option<u32> {
        if !names_enabled {
            return None;
        }
        self.fill_label(chat);
        self.folded.clear();
        self.folded.extend(self.label.chars().map(text::fold_char));
        let haystack = Utf32Str::new(&self.folded, &mut self.label_chars);
        pattern.score(haystack, &mut self.matcher)
    }

    fn fill_label(&mut self, chat: &Chat) {
        self.label.clear();
        self.label.push_str(&chat.title);
        self.label.push(' ');
        self.label.push_str(&chat.leaf);
    }

    pub fn find_name_letters(&mut self, chat: &Chat, q: &Query) -> Vec<usize> {
        if q.text.is_empty() || !q.names {
            return Vec::new();
        }
        let pattern = build_name_pattern(&text::fold_case(&q.text));
        self.fill_label(chat);
        self.folded.clear();
        self.folded.extend(self.label.chars().map(text::fold_char));
        let haystack = Utf32Str::new(&self.folded, &mut self.label_chars);
        let is_grapheme_haystack = matches!(haystack, Utf32Str::Unicode(_));
        let mut positions = Vec::new();
        let Some(_) = pattern.indices(haystack, &mut self.matcher, &mut positions) else {
            return Vec::new();
        };
        let units = list_unit_starts(&self.folded, is_grapheme_haystack);
        let starts = positions
            .iter()
            .filter_map(|&position| units.get(position as usize).copied());
        extend_over_marks(&self.label, starts)
    }
}

#[cfg(test)]
mod tests;
