use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::chats::retention::describe_days_left;
use crate::chats::{Chat, format_age_phrase, format_size};
use crate::color::Rgb;
use crate::features::picker::folders::{FolderRow, find_dir_key};
use crate::search::Via;
use crate::skin::{Colors, Skin};
use crate::term::{BOLD, Caps, Mark, Painter};
use crate::text;
use crate::ui::Line;

use super::{Feature, Support};

pub struct Details;

impl Feature for Details {
    fn name(&self) -> &'static str {
        "Details pane"
    }

    fn support(&self, _caps: &Caps, size: (usize, usize)) -> Support {
        if size.0 < 40 || size.1 < 16 {
            return Support::Unavailable("terminal too small for the details pane".to_string());
        }
        Support::Full
    }
}

fn pick_palette_color(colors: &Colors, slot: usize) -> Rgb {
    if colors.project.is_empty() {
        return colors.text;
    }
    colors.project[slot % colors.project.len()]
}

fn pick_heading_stops(colors: &Colors) -> Vec<Rgb> {
    colors.neon.iter().rev().take(2).copied().collect()
}

fn pick_rule_stops(colors: &Colors) -> Vec<Rgb> {
    colors.neon.iter().rev().copied().collect()
}

pub fn format_local_time(ts_ms: i64) -> String {
    let Ok(stamp) = Timestamp::from_millisecond(ts_ms) else {
        return String::new();
    };
    stamp
        .to_zoned(TimeZone::system())
        .strftime("%d %b %H:%M")
        .to_string()
}

pub fn find_matched_letters(line: &str, words: &[String]) -> Vec<usize> {
    let glyphs: Vec<char> = line.chars().collect();
    let mut lowered = String::with_capacity(line.len());
    let mut owners = Vec::with_capacity(line.len());
    for (index, glyph) in glyphs.iter().enumerate() {
        if *glyph == '\u{307}' && lowered.ends_with('i') {
            continue;
        }
        for lower in text::fold_case(&glyph.to_string()).chars() {
            lowered.push(lower);
            owners.extend(std::iter::repeat_n(index, lower.len_utf8()));
        }
    }
    let mut matched = vec![false; glyphs.len()];
    for word in words.iter().filter(|word| !word.is_empty()) {
        for (start, found) in lowered.match_indices(word.as_str()) {
            for &owner in &owners[start..start + found.len()] {
                matched[owner] = true;
            }
        }
    }
    for index in 1..glyphs.len() {
        matched[index] |= matched[index - 1] && text::char_width(glyphs[index]) == 0;
    }
    (0..glyphs.len()).filter(|&index| matched[index]).collect()
}

fn cut_excerpt_around_match(prompt: &str, words: &[String], cells: usize) -> String {
    let Some(&first) = find_matched_letters(prompt, words).first() else {
        return prompt.to_string();
    };
    if first <= cells {
        return prompt.to_string();
    }
    let tail: String = prompt.chars().skip(first - cells / 3).collect();
    format!("… {}", tail.trim_start())
}

struct Pane<'a> {
    painter: &'a Painter,
    colors: &'a Colors,
    width: usize,
    lines: Vec<String>,
}

impl<'a> Pane<'a> {
    fn new(skin: &'a Skin, painter: &'a Painter, width: usize) -> Pane<'a> {
        Pane {
            painter,
            colors: &skin.colors,
            width,
            lines: Vec::new(),
        }
    }

    fn start_line(&self) -> Line<'a> {
        Line::new(self.painter, self.width)
    }

    fn add(&mut self, line: Line) {
        self.lines.push(line.finish());
    }

    fn add_blank(&mut self) {
        let line = self.start_line();
        self.add(line);
    }

    fn add_rule(&mut self, cells: usize) {
        let mut rule = self.start_line();
        rule.push("", "  ");
        rule.push_gradient(
            "",
            &self.painter.glyph(Mark::Rule).repeat(cells),
            &pick_rule_stops(self.colors),
        );
        self.add(rule);
        self.add_blank();
    }

    fn add_heading(&mut self, heading: &str) {
        let mut line = self.start_line();
        line.push("", "  ");
        line.push_gradient(BOLD, heading, &pick_heading_stops(self.colors));
        self.add(line);
        self.add_blank();
    }

    fn add_shaded_heading(&mut self, heading: &str) {
        let shades = format!(
            "{}{}{}",
            self.painter.glyph(Mark::ShadeLight),
            self.painter.glyph(Mark::ShadeMedium),
            self.painter.glyph(Mark::ShadeDark)
        );
        self.add_heading(&format!("{shades} {heading}"));
    }

    fn measure_wrap_width(&self) -> usize {
        self.width.saturating_sub(6).max(3)
    }

    fn start_prompt_line(&self, part_index: usize) -> Line<'a> {
        let mut line = self.start_line();
        if part_index > 0 {
            line.push("", "    ");
            return line;
        }
        line.push("", "  ");
        line.push(
            &self.painter.fg(self.colors.pointer),
            &self.painter.glyph(Mark::Prompt),
        );
        line.push("", " ");
        line
    }

    fn add_matched_prompt(&mut self, chat: &Chat, via: &Via, words: &[String]) {
        let Via::Prompt(index) = via else {
            return;
        };
        let Some(prompt) = chat.prompts.get(*index) else {
            return;
        };
        self.add_blank();
        self.add_shaded_heading("MATCHED PROMPT");
        let excerpt = cut_excerpt_around_match(prompt, words, self.measure_wrap_width());
        let plain_style = self.painter.fg(self.colors.text);
        let match_style = format!("{}{BOLD}", self.painter.fg(self.colors.accent));
        for (part_index, part) in text::wrap(&excerpt, self.measure_wrap_width(), 5)
            .iter()
            .enumerate()
        {
            let mut line = self.start_prompt_line(part_index);
            let letters = find_matched_letters(part, words);
            let free = line.count_free_cells();
            line.push_marked([&plain_style, &match_style], part, &letters, free);
            self.add(line);
        }
    }

    fn push_fact_line(&mut self, key: &str, value: &str, color: Rgb) {
        let mut line = self.start_line();
        line.push("", "  ");
        line.push(
            &self.painter.fg(self.colors.accent),
            &self.painter.glyph(Mark::Detail),
        );
        line.push("", " ");
        line.push(&self.painter.fg(self.colors.dim), &format!("{key:<9}"));
        line.push(&self.painter.fg(color), value);
        self.add(line);
    }

    fn add_summary(&mut self, chat: &Chat, now_ms: i64) {
        let colors = self.colors;
        let separator = self.painter.glyph(Mark::Separator);
        let inner = self.width.saturating_sub(4);
        self.add_blank();
        let mut title = self.start_line();
        title.push("", "  ");
        title.push_gradient_within(BOLD, &chat.title, &colors.neon, inner);
        self.add(title);
        self.add_rule(inner);
        let facts = [
            ("folder", chat.dir.clone(), colors.text),
            (
                "branch",
                chat.branch.clone().unwrap_or_else(|| "none".to_string()),
                pick_palette_color(colors, 3),
            ),
            (
                "model",
                chat.model.clone().unwrap_or_else(|| "unknown".to_string()),
                pick_palette_color(colors, 2),
            ),
            (
                "active",
                format!(
                    "{}  {}  {}",
                    format_age_phrase(now_ms, chat.ts_ms),
                    separator,
                    format_local_time(chat.ts_ms)
                ),
                pick_palette_color(colors, 4),
            ),
            (
                "prompts",
                format!("{}  {}  {}", chat.count, separator, format_size(chat.size)),
                pick_palette_color(colors, 0),
            ),
            ("session", chat.id.chars().take(8).collect(), colors.dim),
        ];
        for (key, value, color) in facts {
            self.push_fact_line(key, &value, color);
        }
    }

    fn add_note(&mut self, note: &str) {
        self.add_blank();
        let style = format!("{}{BOLD}", self.painter.fg(self.colors.accent));
        for part in text::wrap(note, self.width.saturating_sub(4).max(3), 5) {
            let mut line = self.start_line();
            line.push("", "  ");
            line.push(&style, &part);
            self.add(line);
        }
    }

    fn add_status_note(&mut self, chat: &Chat) {
        if let Some(days) = chat.days_left {
            self.add_note(&describe_days_left(days));
        }
        if chat.is_in_trash {
            self.add_note("You deleted this chat. Enter brings it back.");
        }
        if chat.is_gone {
            self.add_note(
                "This chat's file is gone. What you typed is still here, Claude's answers are not.",
            );
        }
    }

    fn add_folder_summary(&mut self, row: &FolderRow, now_ms: i64) {
        let colors = self.colors;
        let inner = self.width.saturating_sub(4);
        self.add_blank();
        for part in text::wrap(&row.dir, inner.max(1), 3) {
            let mut path = self.start_line();
            path.push("", "  ");
            path.push_gradient_within(BOLD, &part, &colors.neon, inner);
            self.add(path);
        }
        self.add_rule(inner);
        let (count_text, last_text) = match (row.chats, row.last_ms) {
            (0, _) | (_, None) => ("no chats here yet".to_string(), None),
            (1, Some(last)) => ("1 chat here".to_string(), Some(last)),
            (many, Some(last)) => (format!("{many} chats here"), Some(last)),
        };
        let mut facts = vec![("chats", count_text, pick_palette_color(colors, 0))];
        if let Some(last) = last_text {
            let age = format!(
                "{}  {}  {}",
                format_age_phrase(now_ms, last),
                self.painter.glyph(Mark::Separator),
                format_local_time(last)
            );
            facts.push(("last use", age, pick_palette_color(colors, 4)));
        }
        for (key, value, color) in facts {
            self.push_fact_line(key, &value, color);
        }
    }

    fn add_folder_chat_titles(&mut self, row: &FolderRow, chats: &[Chat]) {
        let key = find_dir_key(&row.dir);
        let mut here: Vec<&Chat> = chats
            .iter()
            .filter(|chat| find_dir_key(&chat.dir) == key)
            .collect();
        if here.is_empty() {
            return;
        }
        here.sort_by_key(|chat| std::cmp::Reverse(chat.ts_ms));
        self.add_blank();
        self.add_shaded_heading("RECENT CHATS");
        let style = self.painter.fg(self.colors.text);
        for chat in here.iter().take(5) {
            let mut line = self.start_prompt_line(0);
            let free = line.count_free_cells();
            line.push_within(&style, &chat.title, free);
            self.add(line);
        }
    }

    fn add_recent_prompts(&mut self, chat: &Chat) {
        self.add_blank();
        self.add_shaded_heading("RECENT PROMPTS");
        for prompt in chat.prompts.iter().take(5) {
            let color = match prompt.starts_with('/') {
                true => pick_palette_color(self.colors, 2),
                false => self.colors.text,
            };
            let style = self.painter.fg(color);
            for (part_index, part) in text::wrap(prompt, self.measure_wrap_width(), 3)
                .iter()
                .enumerate()
            {
                let mut line = self.start_prompt_line(part_index);
                line.push(&style, part);
                self.add(line);
            }
            self.add_blank();
        }
    }
}

pub fn details_lines(
    chat: &Chat,
    via: &Via,
    words: &[String],
    width: usize,
    skin: &Skin,
    painter: &Painter,
    now_ms: i64,
) -> Vec<String> {
    let mut pane = Pane::new(skin, painter, width);
    pane.add_matched_prompt(chat, via, words);
    pane.add_summary(chat, now_ms);
    pane.add_status_note(chat);
    pane.add_recent_prompts(chat);
    pane.lines
}

pub fn matched_prompt_lines(
    chat: &Chat,
    via: &Via,
    words: &[String],
    width: usize,
    skin: &Skin,
    painter: &Painter,
) -> Vec<String> {
    let mut pane = Pane::new(skin, painter, width);
    pane.add_matched_prompt(chat, via, words);
    pane.lines
}

pub fn folder_details_lines(
    row: &FolderRow,
    chats: &[Chat],
    width: usize,
    skin: &Skin,
    painter: &Painter,
    now_ms: i64,
) -> Vec<String> {
    let mut pane = Pane::new(skin, painter, width);
    pane.add_folder_summary(row, now_ms);
    pane.add_folder_chat_titles(row, chats);
    pane.lines
}

#[cfg(test)]
mod tests;
