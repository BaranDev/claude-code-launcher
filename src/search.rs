use std::cmp::Reverse;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::chats::Chat;
use crate::text;

#[derive(Clone, Debug)]
pub struct Query {
    pub words: Vec<String>,
    pub text: String,
    pub names: bool,
    pub prompts: bool,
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
    label_chars: Vec<char>,
}

pub fn parse_query(q: &str) -> Query {
    let mut has_name_token = false;
    let mut has_prompt_token = false;
    let mut kept: Vec<&str> = Vec::new();
    for word in q.split_whitespace() {
        match word.to_lowercase().as_str() {
            "@name" => has_name_token = true,
            "@prompt" => has_prompt_token = true,
            _ => kept.push(word),
        }
    }
    let text = kept.join(" ");
    let words = text.split_whitespace().map(str::to_lowercase).collect();
    Query {
        words,
        text,
        names: has_name_token || !has_prompt_token,
        prompts: has_prompt_token,
    }
}

pub fn scope_line(q: &Query) -> &'static str {
    match (q.names, q.prompts) {
        (true, true) => "name search enabled · prompt search enabled",
        (false, true) => "prompt search enabled",
        _ => "name search enabled",
    }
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
        let pattern = build_name_pattern(&q.text);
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
        let haystack = Utf32Str::new(&self.label, &mut self.label_chars);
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
        let pattern = build_name_pattern(&q.text);
        self.fill_label(chat);
        let haystack = Utf32Str::new(&self.label, &mut self.label_chars);
        let is_grapheme_haystack = matches!(haystack, Utf32Str::Unicode(_));
        let mut positions = Vec::new();
        let Some(_) = pattern.indices(haystack, &mut self.matcher, &mut positions) else {
            return Vec::new();
        };
        let units = list_unit_starts(&self.label, is_grapheme_haystack);
        let starts = positions
            .iter()
            .filter_map(|&position| units.get(position as usize).copied());
        extend_over_marks(&self.label, starts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::Chat;

    fn chat(title: &str, leaf: &str, prompts: &[&str]) -> Chat {
        Chat {
            id: title.to_string(),
            dir: format!("/x/{leaf}"),
            leaf: leaf.to_string(),
            ts_ms: 0,
            title: title.to_string(),
            branch: None,
            model: None,
            size: 0,
            count: prompts.len(),
            prompts: prompts.iter().map(|p| p.to_string()).collect(),
            prompts_lower: prompts.iter().map(|p| p.to_lowercase()).collect(),
        }
    }

    #[test]
    fn token_position_does_not_matter() {
        assert_eq!(
            parse_query("visual effects @prompt").words,
            parse_query("visual @prompt effects").words
        );
        assert!(parse_query("visual @PROMPT effects").prompts);
    }

    #[test]
    fn no_token_means_name_search() {
        let q = parse_query("vee");
        assert!(q.names && !q.prompts);
    }

    #[test]
    fn only_prompt_token_disables_names() {
        let q = parse_query("@prompt vee");
        assert!(!q.names && q.prompts);
    }

    #[test]
    fn both_tokens_enable_both() {
        let q = parse_query("@name x @prompt");
        assert!(q.names && q.prompts);
        assert_eq!(q.text, "x");
    }

    #[test]
    fn lookalike_is_plain_text() {
        let q = parse_query("@names x@prompt");
        assert_eq!(q.text, "@names x@prompt");
        assert!(q.names && !q.prompts);
    }

    #[test]
    fn prompt_search_needs_all_words_in_one_prompt() {
        let split = [chat("a", "a", &["fix visual bug", "effects pass"])];
        let joined = [chat("a", "a", &["visual effects pass"])];
        let q = parse_query("visual effects @prompt");
        let mut searcher = Searcher::new();
        assert!(searcher.search(&split, &q).is_empty());
        let hits = searcher.search(&joined, &q);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].via, Via::Prompt(0));
    }

    #[test]
    fn prompt_search_covers_old_prompts() {
        let mut prompts: Vec<String> = (0..40).map(|n| format!("filler {n}")).collect();
        prompts[30] = "needle here".to_string();
        let refs: Vec<&str> = prompts.iter().map(String::as_str).collect();
        let chats = [chat("a", "a", &refs)];
        let hits = Searcher::new().search(&chats, &parse_query("needle @prompt"));
        assert_eq!(
            hits,
            vec![Hit {
                index: 0,
                via: Via::Prompt(30)
            }]
        );
    }

    #[test]
    fn name_hits_rank_before_prompt_hits() {
        let chats = [
            chat("other", "other", &["fix login"]),
            chat("login page", "web", &[]),
        ];
        let hits = Searcher::new().search(&chats, &parse_query("@name @prompt login"));
        assert_eq!(
            hits,
            vec![
                Hit {
                    index: 1,
                    via: Via::Name
                },
                Hit {
                    index: 0,
                    via: Via::Prompt(0)
                },
            ]
        );
    }

    #[test]
    fn chat_in_both_scopes_is_a_name_hit() {
        let chats = [chat("login page", "web", &["login bug"])];
        let hits = Searcher::new().search(&chats, &parse_query("@name @prompt login"));
        assert_eq!(
            hits,
            vec![Hit {
                index: 0,
                via: Via::Name
            }]
        );
    }

    #[test]
    fn name_ties_keep_recency_order() {
        let chats = [chat("login", "a", &[]), chat("login", "a", &[])];
        let hits = Searcher::new().search(&chats, &parse_query("login"));
        assert_eq!(
            hits.iter().map(|hit| hit.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
    }

    #[test]
    fn better_name_score_wins_over_recency() {
        let chats = [chat("l o g i n x", "a", &[]), chat("login", "a", &[])];
        let hits = Searcher::new().search(&chats, &parse_query("login"));
        assert_eq!(hits[0].index, 1);
    }

    #[test]
    fn empty_text_returns_everything_in_order() {
        let chats = [chat("a", "a", &[]), chat("b", "b", &[])];
        let hits = Searcher::new().search(&chats, &parse_query("@prompt"));
        assert_eq!(
            hits,
            vec![
                Hit {
                    index: 0,
                    via: Via::Name
                },
                Hit {
                    index: 1,
                    via: Via::Name
                },
            ]
        );
    }

    #[test]
    fn scope_line_text() {
        assert_eq!(
            scope_line(&parse_query("@name @prompt")),
            "name search enabled · prompt search enabled"
        );
        assert_eq!(scope_line(&parse_query("x")), "name search enabled");
        assert_eq!(
            scope_line(&parse_query("@prompt x")),
            "prompt search enabled"
        );
    }

    #[test]
    #[ignore]
    fn search_is_fast_on_real_history() {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        else {
            return;
        };
        let claude_dir = std::path::Path::new(&home).join(".claude");
        if !claude_dir.join("history.jsonl").exists() {
            return;
        }
        let chats = crate::chats::load_chats(&claude_dir, 50);
        let words = [
            "login", "visual", "fix", "test", "vee", "rust", "build", "error", "launcher", "skin",
            "chat", "color", "terminal", "search", "api", "driver", "mobile", "push", "payment",
            "the",
        ];
        let mut searcher = Searcher::new();
        let mut slowest = std::time::Duration::ZERO;
        for word in words {
            let query = parse_query(&format!("@name @prompt {word}"));
            let started = std::time::Instant::now();
            let hits = searcher.search(&chats, &query);
            let elapsed = started.elapsed();
            std::hint::black_box(hits);
            slowest = slowest.max(elapsed);
            assert!(elapsed.as_millis() < 5, "{word} took {elapsed:?}");
        }
        println!("chats={} slowest search={slowest:?}", chats.len());
    }

    #[test]
    fn name_letters_point_at_matched_chars() {
        let found = chat("VEE Frontend Chat", "vee", &[]);
        let mut searcher = Searcher::new();
        assert_eq!(
            searcher.find_name_letters(&found, &parse_query("fro")),
            vec![4, 5, 6]
        );
        assert!(
            searcher
                .find_name_letters(&found, &parse_query("@prompt fro"))
                .is_empty()
        );
        assert!(
            searcher
                .find_name_letters(&found, &parse_query(""))
                .is_empty()
        );
        assert!(
            searcher
                .find_name_letters(&found, &parse_query("zzz"))
                .is_empty()
        );
    }

    #[test]
    fn name_letters_keep_marks_with_their_letter() {
        let mut searcher = Searcher::new();
        let wide = chat("Cafe\u{301} 日本 chat", "x", &[]);
        assert_eq!(
            searcher.find_name_letters(&wide, &parse_query("chat")),
            vec![9, 10, 11, 12]
        );
        assert_eq!(
            searcher.find_name_letters(&wide, &parse_query("cafe")),
            vec![0, 1, 2, 3, 4]
        );
        let accented = chat("Cafe\u{301}", "x", &[]);
        assert_eq!(
            searcher.find_name_letters(&accented, &parse_query("cafe")),
            vec![0, 1, 2, 3, 4]
        );
        assert_eq!(
            searcher.find_name_letters(&accented, &parse_query("x")),
            vec![6]
        );
    }
}
