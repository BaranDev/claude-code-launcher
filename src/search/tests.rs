use super::*;
use crate::chats::Chat;

fn scope_line(query: &Query) -> String {
    scope_line_with(query, "·")
}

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
        prompts_lower: prompts.iter().map(|p| crate::text::fold_case(p)).collect(),
        transcript: std::path::PathBuf::new(),
        ..Chat::default()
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
fn folder_token_sets_folders_and_keeps_other_flags_parsed() {
    let q = parse_query("@folder @prompt @name code");
    assert!(q.folders && q.prompts && q.names);
    assert_eq!(q.text, "code");
    assert!(!q.enables(ScopeKind::Name) && !q.enables(ScopeKind::Prompt));
    assert!(q.enables(ScopeKind::Folder));
    assert_eq!(scope_line(&q), "folder search enabled");
    assert!(!parse_query("@name x").folders);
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
    let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
        return;
    };
    let claude_dir = std::path::Path::new(&home).join(".claude");
    if !claude_dir.join("history.jsonl").exists() {
        return;
    }
    let cache = tempfile::tempdir().unwrap();
    let progress = crate::chats::index::IndexProgress::default();
    let chats = crate::chats::index::load_indexed_chats(&claude_dir, cache.path(), &progress);
    let words = [
        "login", "visual", "fix", "test", "vee", "rust", "build", "error", "launcher", "skin",
        "chat", "color", "terminal", "search", "api", "driver", "mobile", "push", "payment", "the",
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

#[test]
fn name_search_folds_turkish_capitals_and_dotless_i() {
    let chats = [chat("ÇÖZÜM notları", "ısı", &[])];
    let mut searcher = Searcher::new();
    assert_eq!(searcher.search(&chats, &parse_query("çözüm")).len(), 1);
    assert_eq!(searcher.search(&chats, &parse_query("ısı")).len(), 1);
}

#[test]
fn prompt_search_folds_non_ascii_case_on_both_sides() {
    let chats = [chat("a", "a", &["İSTANBUL gezisi", "ÇAY saati"])];
    let mut searcher = Searcher::new();
    let istanbul = searcher.search(&chats, &parse_query("İstanbul @prompt"));
    assert_eq!(istanbul[0].via, Via::Prompt(0));
    let tea = searcher.search(&chats, &parse_query("çay @prompt"));
    assert_eq!(tea[0].via, Via::Prompt(1));
}

#[test]
fn prompt_only_scope_ignores_titles_and_keeps_chat_order() {
    let chats = [
        chat("login page", "web", &[]),
        chat("first", "a", &["login bug"]),
        chat("second", "b", &["login fix"]),
    ];
    let hits = Searcher::new().search(&chats, &parse_query("login @prompt"));
    assert_eq!(
        hits,
        vec![
            Hit {
                index: 1,
                via: Via::Prompt(0)
            },
            Hit {
                index: 2,
                via: Via::Prompt(0)
            },
        ]
    );
}

#[test]
fn prompt_search_finds_turkish_i_in_both_directions() {
    let chats = [chat(
        "a",
        "a",
        &["İstanbul gezi", "istanbul notes", "ISI ısı"],
    )];
    let mut searcher = Searcher::new();
    for query in ["İstanbul @prompt", "istanbul @prompt", "ISTANBUL @prompt"] {
        let hits = searcher.search(&chats, &parse_query(query));
        assert_eq!(hits[0].via, Via::Prompt(0), "{query}");
    }
    for query in ["isi @prompt", "ısı @prompt", "İSİ @prompt", "Isı @prompt"] {
        let hits = searcher.search(&chats, &parse_query(query));
        assert_eq!(hits[0].via, Via::Prompt(2), "{query}");
    }
}

#[test]
fn name_search_matches_every_turkish_i_form() {
    let chats = [
        chat("ÇALIŞMA notları", "a", &[]),
        chat("İSTANBUL planı", "b", &[]),
    ];
    let mut searcher = Searcher::new();
    let hits = searcher.search(&chats, &parse_query("çalışma"));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].index, 0);
    let hits = searcher.search(&chats, &parse_query("istanbul"));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].index, 1);
    let hits = searcher.search(&chats, &parse_query("İSTANBUL"));
    assert_eq!(hits.len(), 1);
}

#[test]
fn name_letters_land_on_the_original_characters_after_folding() {
    let chat = chat("İSTANBUL planı", "x", &[]);
    let q = parse_query("istanbul");
    let letters = Searcher::new().find_name_letters(&chat, &q);
    assert_eq!(letters, (0..8).collect::<Vec<_>>());
    let q = parse_query("plani");
    let letters = Searcher::new().find_name_letters(&chat, &q);
    assert_eq!(letters, (9..14).collect::<Vec<_>>());
}

#[test]
fn name_letters_stay_aligned_when_folding_changes_byte_lengths() {
    let chat = chat("İSTANBUL x", "k", &[]);
    let letters = Searcher::new().find_name_letters(&chat, &parse_query("x"));
    assert_eq!(letters, vec![9]);
}

#[test]
fn scope_line_takes_the_skin_separator() {
    assert_eq!(
        scope_line_with(&parse_query("@name @prompt"), "-"),
        "name search enabled - prompt search enabled"
    );
}
