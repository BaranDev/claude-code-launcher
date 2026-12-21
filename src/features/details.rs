use jiff::Timestamp;
use jiff::tz::TimeZone;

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

fn format_local_time(ts_ms: i64) -> String {
    let Ok(stamp) = Timestamp::from_millisecond(ts_ms) else {
        return String::new();
    };
    stamp
        .to_zoned(TimeZone::system())
        .strftime("%d %b %H:%M")
        .to_string()
}

fn find_matched_letters(line: &str, words: &[String]) -> Vec<usize> {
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
        let mut rule = self.start_line();
        rule.push("", "  ");
        rule.push_gradient(
            "",
            &self.painter.glyph(Mark::Rule).repeat(inner),
            &pick_rule_stops(colors),
        );
        self.add(rule);
        self.add_blank();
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
        let mut rule = self.start_line();
        rule.push("", "  ");
        rule.push_gradient(
            "",
            &self.painter.glyph(Mark::Rule).repeat(inner),
            &pick_rule_stops(colors),
        );
        self.add(rule);
        self.add_blank();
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
    let mut pane = Pane {
        painter,
        colors: &skin.colors,
        width,
        lines: Vec::new(),
    };
    pane.add_matched_prompt(chat, via, words);
    pane.add_summary(chat, now_ms);
    pane.add_recent_prompts(chat);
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
    let mut pane = Pane {
        painter,
        colors: &skin.colors,
        width,
        lines: Vec::new(),
    };
    pane.add_folder_summary(row, now_ms);
    pane.add_folder_chat_titles(row, chats);
    pane.lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    fn visible_text(line: &str) -> String {
        let mut text = String::new();
        let mut in_escape = false;
        for glyph in line.chars() {
            match (in_escape, glyph) {
                (true, 'm') => in_escape = false,
                (true, _) => {}
                (false, '\x1b') => in_escape = true,
                (false, _) => text.push(glyph),
            }
        }
        text
    }

    fn sample_chat() -> Chat {
        let prompts = [
            "ok",
            "/clear",
            "we want no new dependency",
            "find the needle in this prompt",
            "oldest of the shown five",
            "never shown",
        ];
        Chat {
            id: "38006674-aaaa-bbbb".to_string(),
            dir: "D:\\git clones\\ozbul projects\\vee".to_string(),
            leaf: "vee".to_string(),
            ts_ms: 1_765_986_060_000,
            title: "VEE Frontend Chat".to_string(),
            branch: None,
            model: Some("Opus 5.5".to_string()),
            size: 1_503_238_553,
            count: 2929,
            prompts: prompts.iter().map(|p| p.to_string()).collect(),
            prompts_lower: prompts.iter().map(|p| text::fold_case(p)).collect(),
            transcript: std::path::PathBuf::new(),
        }
    }

    fn lines_for(via: Via, words: &[String], width: usize, painter: &Painter) -> Vec<String> {
        let chat = sample_chat();
        let now = chat.ts_ms + 30_000;
        details_lines(&chat, &via, words, width, &builtin_skin(), painter, now)
    }

    #[test]
    fn details_show_matched_prompt() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let words = vec!["needle".to_string()];
        let lines = lines_for(Via::Prompt(3), &words, 60, &painter);
        let texts: Vec<String> = lines.iter().map(|line| visible_text(line)).collect();
        let heading = texts
            .iter()
            .position(|line| line.contains("MATCHED PROMPT"))
            .expect("matched prompt heading");
        let title = texts
            .iter()
            .position(|line| line.contains("VEE Frontend Chat"))
            .expect("title");
        assert!(heading < title);
        assert!(
            texts
                .iter()
                .any(|line| line.contains(&sample_chat().prompts[3]))
        );
        let accent = painter.fg(builtin_skin().colors.accent);
        assert!(
            lines
                .iter()
                .any(|line| line.contains(&format!("{accent}{BOLD}needle")))
        );
    }

    #[test]
    fn skin_shades_and_marks_reach_the_details_pane() {
        let skin = crate::skin::parse_skin(
            "[glyphs]\nshade_light = \"1\"\nshade_medium = \"2\"\nshade_dark = \"3\"\n\
             detail = \"*\"\nseparator = \"|\"\n",
            None,
        )
        .0;
        let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
        let text = lines_for(Via::Name, &[], 60, &painter)
            .iter()
            .map(|line| visible_text(line))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("123 RECENT PROMPTS"));
        assert!(text.contains("* active   just now  |  "));
    }

    #[test]
    fn name_hits_show_no_matched_prompt() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let texts: Vec<String> = lines_for(Via::Name, &[], 60, &painter)
            .iter()
            .map(|line| visible_text(line))
            .collect();
        assert!(!texts.iter().any(|line| line.contains("MATCHED PROMPT")));
        assert!(texts[1].contains("VEE Frontend Chat"));
    }

    #[test]
    fn shows_facts_and_five_recent_prompts() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let text = lines_for(Via::Name, &[], 60, &painter)
            .iter()
            .map(|line| visible_text(line))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("◢ folder   D:\\git clones\\ozbul projects\\vee"));
        assert!(text.contains("◢ branch   none"));
        assert!(text.contains("◢ model    Opus 5.5"));
        assert!(text.contains("◢ active   just now  ·  "));
        assert!(text.contains("◢ prompts  2929  ·  1.4 GB"));
        assert!(text.contains("◢ session  38006674"));
        assert!(text.contains("░▒▓ RECENT PROMPTS"));
        assert!(text.contains("› oldest of the shown five"));
        assert!(!text.contains("never shown"));
    }

    #[test]
    fn folder_last_use_reads_just_now_and_minutes_ago() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let row = FolderRow {
            dir: "D:\\demo".to_string(),
            chats: 2,
            last_ms: Some(1_000_000),
        };
        let skin = builtin_skin();
        let render = |now_ms: i64| {
            folder_details_lines(&row, &[], 60, &skin, &painter, now_ms)
                .iter()
                .map(|line| visible_text(line))
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(render(1_030_000).contains("just now  \u{b7}  "));
        assert!(!render(1_030_000).contains("now ago"));
        assert!(render(1_000_000 + 5 * 60_000).contains("5m ago  \u{b7}  "));
    }

    #[test]
    fn far_match_is_shown_as_an_excerpt() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let mut chat = sample_chat();
        let long = format!("{} the needle is here", "filler words ".repeat(40));
        chat.prompts[3] = long.clone();
        chat.prompts_lower[3] = text::fold_case(&long);
        let words = vec!["needle".to_string()];
        let lines = details_lines(
            &chat,
            &Via::Prompt(3),
            &words,
            40,
            &builtin_skin(),
            &painter,
            0,
        );
        let text = lines
            .iter()
            .map(|line| visible_text(line))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("needle"));
    }

    #[test]
    fn every_width_fits() {
        let words = vec!["needle".to_string(), "日本".to_string()];
        for painter in [
            Painter::new(ColorMode::TrueColor, true),
            Painter::new(ColorMode::Palette16, false),
        ] {
            for width in 0..=120 {
                for via in [Via::Name, Via::Prompt(3), Via::Prompt(99)] {
                    for line in lines_for(via, &words, width, &painter) {
                        assert_eq!(text::width(&visible_text(&line)), width, "{width}");
                    }
                }
            }
        }
    }
}
