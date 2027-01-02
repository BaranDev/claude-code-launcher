use super::layout::{Layout, Mode};
use crate::search::scopes::{SCOPES, Scope, find_scope};
use crate::text;
use crate::ui::Rect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestions {
    pub start: usize,
    pub end: usize,
    pub items: Vec<&'static Scope>,
    pub selected: usize,
}

pub(super) fn find_byte_at(query: &str, char_index: usize) -> usize {
    query
        .char_indices()
        .nth(char_index)
        .map_or(query.len(), |(byte, _)| byte)
}

fn find_word_start(query: &str, before: usize) -> usize {
    let typed: usize = query[..before]
        .chars()
        .rev()
        .take_while(|letter| !letter.is_whitespace())
        .map(char::len_utf8)
        .sum();
    before - typed
}

fn find_word_end(query: &str, from: usize) -> usize {
    query[from..]
        .find(char::is_whitespace)
        .map_or(query.len(), |space| from + space)
}

fn list_present_scopes(query: &str, start: usize, end: usize) -> Vec<&'static Scope> {
    let others = format!("{} {}", &query[..start], &query[end..]);
    others.split_whitespace().filter_map(find_scope).collect()
}

pub fn find_suggestions(query: &str, cursor: usize) -> Option<Suggestions> {
    let before = find_byte_at(query, cursor);
    let start = find_word_start(query, before);
    let typed = &query[start..before];
    if !typed.starts_with('@') || find_scope(typed).is_some() {
        return None;
    }
    let end = find_word_end(query, before);
    let present = list_present_scopes(query, start, end);
    let prefix = typed.to_lowercase();
    let items: Vec<&'static Scope> = SCOPES
        .iter()
        .filter(|scope| scope.token.starts_with(&prefix) && !present.contains(scope))
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(Suggestions {
        start,
        end,
        items,
        selected: 0,
    })
}

impl Suggestions {
    fn find_widest(&self, pick_text: fn(&Scope) -> &'static str) -> usize {
        self.items
            .iter()
            .map(|scope| text::width(pick_text(scope)))
            .max()
            .unwrap_or(0)
    }

    pub fn token_width(&self) -> usize {
        self.find_widest(|scope| scope.token)
    }

    fn find_popup_size(&self) -> (usize, usize) {
        let hint_width = self.find_widest(|scope| scope.hint);
        (self.token_width() + hint_width + 6, self.items.len() + 2)
    }
}

pub fn find_popup_area(
    suggestions: &Suggestions,
    typed_before: &str,
    layout: &Layout,
) -> Option<Rect> {
    if layout.mode == Mode::TooSmall {
        return None;
    }
    let (width, height) = suggestions.find_popup_size();
    let top = layout.search.bottom();
    if top + height > layout.footer.y {
        return None;
    }
    let width = width.min(layout.w);
    let search = match layout.mode {
        Mode::Framed | Mode::Open => layout.search.inner(),
        _ => layout.search,
    };
    let anchor = (search.x + 3 + text::width(typed_before)).saturating_sub(2);
    Some(Rect {
        x: anchor.min(layout.w - width),
        y: top,
        w: width,
        h: height,
    })
}

pub fn accept_suggestion(query: &str, suggestions: &Suggestions) -> (String, usize) {
    let token = suggestions.items[suggestions.selected].token;
    let rest = &query[suggestions.end..];
    let gap = match rest.starts_with(' ') {
        true => "",
        false => " ",
    };
    let accepted = format!("{}{token}{gap}{rest}", &query[..suggestions.start]);
    let cursor = query[..suggestions.start].chars().count() + token.chars().count() + 1;
    (accepted, cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(suggestions: &Suggestions) -> Vec<&'static str> {
        suggestions.items.iter().map(|scope| scope.token).collect()
    }

    fn at_end(query: &str) -> Option<Suggestions> {
        find_suggestions(query, query.chars().count())
    }

    #[test]
    fn at_sign_lists_all_scopes() {
        let found = at_end("@").unwrap();
        assert_eq!(tokens(&found), vec!["@name", "@prompt", "@folder"]);
        assert_eq!((found.start, found.end, found.selected), (0, 1, 0));
    }

    #[test]
    fn every_kind_of_space_ends_a_word() {
        for space in [' ', '\u{a0}', '\u{3000}'] {
            assert_eq!(at_end(&format!("\u{15f}{space}b")), None);
            let found = at_end(&format!("\u{15f}{space}@p")).unwrap();
            assert_eq!(tokens(&found), vec!["@prompt"]);
        }
    }

    #[test]
    fn prefix_filters() {
        assert_eq!(tokens(&at_end("@p").unwrap()), vec!["@prompt"]);
        assert_eq!(tokens(&at_end("@PR").unwrap()), vec!["@prompt"]);
        assert_eq!(tokens(&at_end("x @n").unwrap()), vec!["@name"]);
    }

    #[test]
    fn unknown_prefix_gives_none() {
        assert!(at_end("@x").is_none());
        assert!(at_end("plain").is_none());
        assert!(at_end("").is_none());
        assert!(at_end("@name ").is_none());
    }

    #[test]
    fn complete_token_gives_none() {
        assert!(at_end("@name").is_none());
        assert!(at_end("foo @PROMPT").is_none());
    }

    #[test]
    fn present_token_is_not_offered_again() {
        assert_eq!(
            tokens(&at_end("@name foo @").unwrap()),
            vec!["@prompt", "@folder"]
        );
        assert_eq!(tokens(&at_end("@name @prompt @").unwrap()), vec!["@folder"]);
        assert!(at_end("@name @prompt @folder @").is_none());
    }

    #[test]
    fn cursor_in_the_middle_uses_the_word_before_it() {
        let query = "foo @p bar";
        let found = find_suggestions(query, 6).unwrap();
        assert_eq!(tokens(&found), vec!["@prompt"]);
        assert_eq!((found.start, found.end), (4, 6));
        assert!(find_suggestions(query, 3).is_none());
        assert!(find_suggestions(query, 7).is_none());
    }

    #[test]
    fn offsets_are_bytes_and_cursor_is_chars() {
        let query = "日本 @p";
        let found = find_suggestions(query, 5).unwrap();
        assert_eq!((found.start, found.end), (7, 9));
    }

    #[test]
    fn accept_replaces_the_word_and_adds_a_space() {
        let query = "@name foo @p";
        let found = at_end(query).unwrap();
        assert_eq!(
            accept_suggestion(query, &found),
            ("@name foo @prompt ".to_string(), 18)
        );
    }

    #[test]
    fn accept_does_not_double_an_existing_space() {
        let query = "@p foo";
        let found = find_suggestions(query, 2).unwrap();
        assert_eq!(
            accept_suggestion(query, &found),
            ("@prompt foo".to_string(), 8)
        );
    }
}
