use crate::text;

pub(super) struct QueryWindow {
    pub before: String,
    pub at_cursor: String,
    pub after: String,
}

pub(super) fn find_query_window(query: &str, cursor: usize, cells: usize) -> QueryWindow {
    let glyphs: Vec<char> = query.chars().collect();
    let cursor = cursor.min(glyphs.len());
    let cursor_width = glyphs
        .get(cursor)
        .map_or(1, |glyph| text::char_width(*glyph).max(1));
    let mut start = cursor;
    let mut used = cursor_width;
    while start > 0 && used + text::char_width(glyphs[start - 1]) <= cells {
        start -= 1;
        used += text::char_width(glyphs[start]);
    }
    let mut end = (cursor + 1).min(glyphs.len());
    while end < glyphs.len() && used + text::char_width(glyphs[end]) <= cells {
        used += text::char_width(glyphs[end]);
        end += 1;
    }
    QueryWindow {
        before: glyphs[start..cursor].iter().collect(),
        at_cursor: glyphs
            .get(cursor)
            .map_or(" ".to_string(), |glyph| glyph.to_string()),
        after: glyphs[(cursor + 1).min(end)..end].iter().collect(),
    }
}
