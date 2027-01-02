use std::borrow::Cow;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

pub fn char_width(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

pub fn take_cells(s: &str, cells: usize) -> String {
    let mut used = 0;
    let mut taken = String::new();
    for c in s.chars() {
        used += char_width(c);
        if used > cells {
            break;
        }
        taken.push(c);
    }
    taken
}

pub fn clip(s: &str, cells: usize) -> String {
    if width(s) <= cells {
        return s.to_string();
    }
    if cells == 0 {
        return String::new();
    }
    let mut clipped = take_cells(s, cells - 1);
    clipped.push('…');
    clipped
}

pub fn keep_path_end(path: &str, cells: usize) -> String {
    if width(path) <= cells {
        return path.to_string();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut used = 1;
    for glyph in path.chars().rev() {
        used += char_width(glyph);
        if used > cells {
            break;
        }
        kept.push(glyph);
    }
    kept.push('…');
    kept.iter().rev().collect()
}

fn split_long_word(word: &str, cells: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut rest = word;
    while !rest.is_empty() {
        let piece = take_cells(rest, cells);
        if piece.is_empty() {
            let skipped = rest.chars().next().map_or(0, char::len_utf8);
            rest = &rest[skipped..];
            pieces.push(clip("…", cells));
            continue;
        }
        rest = &rest[piece.len()..];
        pieces.push(piece);
    }
    pieces
}

fn fill_lines(s: &str, cells: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in s.split_whitespace() {
        for piece in split_long_word(word, cells) {
            let joined = width(&current) + 1 + width(&piece);
            if current.is_empty() {
                current = piece;
            } else if joined <= cells {
                current.push(' ');
                current.push_str(&piece);
            } else {
                lines.push(std::mem::replace(&mut current, piece));
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn end_with_ellipsis(line: &str, cells: usize) -> String {
    if cells < 2 {
        return clip(line, cells);
    }
    let mut words: Vec<&str> = line.split(' ').collect();
    while words.len() > 1 && width(&words.join(" ")) + 2 > cells {
        words.pop();
    }
    let kept = clip(&words.join(" "), cells.saturating_sub(2));
    format!("{kept} …")
}

pub fn wrap(s: &str, cells: usize, max_lines: usize) -> Vec<String> {
    let mut lines = fill_lines(s, cells);
    if lines.len() <= max_lines {
        return lines;
    }
    lines.truncate(max_lines);
    if let Some(last) = lines.pop() {
        lines.push(end_with_ellipsis(&last, cells));
    }
    lines
}

pub fn fold_char(c: char) -> char {
    if matches!(c, 'I' | '\u{130}' | '\u{131}') {
        return 'i';
    }
    let mut lowered = c.to_lowercase();
    match (lowered.next(), lowered.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

pub fn quote_for_powershell(text: &str) -> String {
    let doubled: String = text
        .chars()
        .flat_map(|letter| {
            let is_quote = matches!(letter, '\'' | '\u{2018}'..='\u{201b}');
            std::iter::repeat_n(letter, if is_quote { 2 } else { 1 })
        })
        .collect();
    format!("'{doubled}'")
}

pub fn fold_case(s: &str) -> String {
    let mut folded = String::with_capacity(s.len());
    let mut previous_was_i = false;
    for c in s.chars() {
        if c == '\u{307}' && previous_was_i {
            continue;
        }
        previous_was_i = matches!(c, 'I' | 'i' | '\u{130}' | '\u{131}');
        match previous_was_i {
            true => folded.push('i'),
            false => folded.extend(c.to_lowercase()),
        }
    }
    folded
}

fn is_unsafe_glyph(glyph: char) -> bool {
    glyph.is_control() || (is_format_char(glyph) && !matches!(glyph, '\u{200c}' | '\u{200d}'))
}

pub fn remove_control_chars(text: &str) -> Cow<'_, str> {
    if !text.chars().any(is_unsafe_glyph) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|glyph| if is_unsafe_glyph(glyph) { ' ' } else { glyph })
            .collect(),
    )
}

pub fn has_tab_or_line_break(text: &str) -> bool {
    text.contains(['\t', '\r', '\n'])
}

pub fn is_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_single_quote_is_doubled_for_powershell() {
        let quoted = quote_for_powershell("C:\\it's \u{2019}here\u{2018}");
        assert_eq!(quoted, "'C:\\it''s \u{2019}\u{2019}here\u{2018}\u{2018}'");
    }

    #[test]
    fn keep_path_end_keeps_the_end_and_fits() {
        let path = "/var/folders/td/609dj45d7gl546wl1mn7dsbh0000gn/T/.tmpjyRyid/npm/ccl";
        let kept = keep_path_end(path, 20);
        assert_eq!(width(&kept), 20);
        assert!(kept.starts_with('…'));
        assert!(kept.ends_with("/npm/ccl"));
        assert_eq!(keep_path_end("/short/ccl", 20), "/short/ccl");
    }

    #[test]
    fn remove_control_chars_blanks_controls_and_format_chars_one_for_one() {
        let hostile = "a\u{202e}b\u{200b}c\u{1b}d\u{9b}e\u{feff}";
        let joined = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} \u{200c}";
        assert!(matches!(remove_control_chars(joined), Cow::Borrowed(_)));
        let cleaned = remove_control_chars(hostile);
        assert_eq!(cleaned, "a b c d e ");
        assert_eq!(cleaned.chars().count(), hostile.chars().count());
        assert!(matches!(remove_control_chars("plain"), Cow::Borrowed(_)));
    }

    #[test]
    fn clip_counts_cell_width() {
        assert_eq!(clip("hello", 5), "hello");
        assert_eq!(clip("hello world", 6), "hello…");
        assert_eq!(width(&clip("日本語のチャット", 7)), 7);
        assert_eq!(clip("ok🎉🎉", 4), "ok…");
    }

    #[test]
    fn clip_handles_zero_cells_and_combining_marks() {
        assert_eq!(clip("hello", 0), "");
        assert_eq!(
            clip("e\u{301}e\u{301}e\u{301}", 3),
            "e\u{301}e\u{301}e\u{301}"
        );
        assert_eq!(width(&clip("e\u{301}e\u{301}e\u{301}e\u{301}", 3)), 3);
    }

    #[test]
    fn wrap_never_exceeds_one_or_two_cells() {
        for cells in 0..=2 {
            for line in wrap("日本語 mixed text here", cells, 2) {
                assert!(width(&line) <= cells, "{line:?} wider than {cells}");
            }
        }
    }

    #[test]
    fn wrap_counts_wide_characters_by_cells() {
        assert_eq!(
            wrap("日本語のチャット", 6, 5),
            vec!["日本語", "のチャ", "ット"]
        );
    }

    #[test]
    fn fold_case_makes_every_turkish_i_the_same() {
        assert_eq!(fold_case("İstanbul ISI ısı Işık"), "istanbul isi isi işik");
        assert_eq!(fold_case("i\u{307}stanbul"), "istanbul");
        assert_eq!(fold_case("ÇÖZÜM Ğ"), "çözüm ğ");
    }

    #[test]
    fn fold_char_keeps_one_char_per_char() {
        let folded: String = "ÇALIŞMA İSTANBUL ısı".chars().map(fold_char).collect();
        assert_eq!(folded, "çalişma istanbul isi");
    }

    #[test]
    fn wrap_limits_lines() {
        assert_eq!(wrap("aa bb cc dd ee", 5, 2), vec!["aa bb", "cc …"]);
    }

    #[test]
    fn wrap_keeps_short_text_whole() {
        assert_eq!(wrap("aa bb cc", 20, 3), vec!["aa bb cc"]);
    }

    #[test]
    fn wrap_breaks_words_longer_than_a_line() {
        assert_eq!(wrap("abcdefgh", 3, 5), vec!["abc", "def", "gh"]);
    }
}
