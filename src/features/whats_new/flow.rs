use crate::features::panel::Rows;
use crate::term::Painter;
use crate::text;
use crate::updates::changelog_markup::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Plain,
    Key,
    Strong,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub piece: Piece,
    pub text: String,
    pub space_before: bool,
}

#[derive(Default)]
pub struct TokenBuilder {
    tokens: Vec<Token>,
    gap: bool,
    open: bool,
}

impl TokenBuilder {
    pub fn gap(&mut self) {
        self.gap = true;
        self.open = false;
    }

    pub fn words(&mut self, piece: Piece, text: &str) {
        for glyph in text.chars() {
            match glyph.is_whitespace() {
                true => self.gap(),
                false => self.add_glyph(piece, glyph),
            }
        }
    }

    pub fn atom(&mut self, piece: Piece, text: &str) {
        self.start_token(piece, text.to_string());
        self.open = false;
    }

    pub fn finish(self) -> Vec<Token> {
        self.tokens
    }

    fn start_token(&mut self, piece: Piece, text: String) {
        self.tokens.push(Token {
            piece,
            text,
            space_before: self.gap,
        });
        self.gap = false;
    }

    fn add_glyph(&mut self, piece: Piece, glyph: char) {
        let is_extending = self.open && self.tokens.last().is_some_and(|last| last.piece == piece);
        let is_appended = match self.tokens.last_mut() {
            Some(last) if is_extending => {
                last.text.push(glyph);
                true
            }
            _ => false,
        };
        if !is_appended {
            self.start_token(piece, glyph.to_string());
        }
        self.open = true;
    }
}

pub fn key_cap_text(painter: &Painter, key: &str) -> String {
    match (key.is_empty(), painter.is_unicode()) {
        (true, _) => String::new(),
        (false, true) => format!(" {key} "),
        (false, false) => format!("[{key}]"),
    }
}

pub fn read_tokens(spans: &[Span], painter: &Painter) -> Vec<Token> {
    let mut builder = TokenBuilder::default();
    for span in spans {
        match span {
            Span::Plain(text) => builder.words(Piece::Plain, text),
            Span::Strong(text) => builder.words(Piece::Strong, text),
            Span::Key(key) => builder.atom(Piece::Key, &key_cap_text(painter, key)),
        }
    }
    builder.finish()
}

pub fn pad_cells(text: &str, cells: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(cells.saturating_sub(text::width(text)))
    )
}

fn wrap_tokens(tokens: Vec<Token>, first_room: usize, rest_room: usize) -> Vec<Vec<Token>> {
    let mut lines: Vec<Vec<Token>> = Vec::new();
    let mut current: Vec<Token> = Vec::new();
    let mut used = 0;
    for mut token in tokens {
        let room = match lines.is_empty() {
            true => first_room,
            false => rest_room,
        };
        if current.is_empty() {
            token.space_before = false;
        }
        let width = text::width(&token.text);
        if !current.is_empty() && used + usize::from(token.space_before) + width > room {
            lines.push(std::mem::take(&mut current));
            used = 0;
            token.space_before = false;
        }
        used += usize::from(token.space_before) + width;
        current.push(token);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn lead_cells(lead: &[(String, String)]) -> usize {
    lead.iter().map(|(_, text)| text::width(text)).sum()
}

pub fn push_flow(
    rows: &mut Rows,
    lead: &[(String, String)],
    indent: usize,
    tokens: Vec<Token>,
    style_of: &dyn Fn(Piece) -> String,
) {
    let first_room = rows.width.saturating_sub(lead_cells(lead));
    let rest_room = rows.width.saturating_sub(indent);
    let mut lines = wrap_tokens(tokens, first_room, rest_room);
    if lines.is_empty() {
        lines.push(Vec::new());
    }
    for (index, line_tokens) in lines.into_iter().enumerate() {
        let mut line = rows.start_line();
        match index {
            0 => {
                for (style, text) in lead {
                    line.push(style, text);
                }
            }
            _ => line.push("", &" ".repeat(indent)),
        }
        for (position, token) in line_tokens.iter().enumerate() {
            if position > 0 && token.space_before {
                line.push(&style_of(Piece::Plain), " ");
            }
            line.push(&style_of(token.piece), &token.text);
        }
        rows.push_line(line);
    }
}
