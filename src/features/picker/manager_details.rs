use crate::chats::retention::describe_days_left;
use crate::chats::{Chat, format_age_phrase};
use crate::color::Rgb;
use crate::features::details::matched_prompt_lines;
use crate::search::Via;
use crate::term::BOLD;
use crate::term::clicks::remember_key;
use crate::text;
use crate::ui::{Line, Rect, Screen};

use super::folder_rows::split_leaf;
use super::folders::find_dir_key;
use super::manager_rows::pick_dot;
use super::render::View;

struct Pane<'v, 'a> {
    view: &'v View<'a>,
    width: usize,
    lines: Vec<String>,
}

impl<'v, 'a> Pane<'v, 'a> {
    fn new(view: &'v View<'a>, area: Rect) -> Pane<'v, 'a> {
        Pane {
            view,
            width: area.w,
            lines: Vec::new(),
        }
    }

    fn draw(self, screen: &mut Screen, area: Rect) {
        for (row, line) in self.lines.into_iter().take(area.h).enumerate() {
            screen.put(area.x, area.y + row, area.w, line);
        }
    }

    fn push(&mut self, style: &str, words: &str) {
        let mut line = Line::new(self.view.painter, self.width);
        line.push(style, words);
        self.lines.push(line.finish());
    }

    fn push_wrapped(&mut self, style: &str, words: &str, most_lines: usize) {
        for part in text::wrap(words, self.width, most_lines) {
            self.push(style, &part);
        }
    }

    fn push_blank(&mut self) {
        self.push("", "");
    }

    fn push_note(&mut self, color: Rgb, note: &str, about: &str) {
        self.push_blank();
        let style = format!("{}{BOLD}", self.view.fg(color));
        self.push_wrapped(&style, note, 2);
        self.push_wrapped(&self.view.fg(self.view.colors.text), about, 3);
    }

    fn push_live_note(&mut self, chat: &Chat) {
        let Some(note) = self.view.picker.live_notes.get(&chat.id) else {
            return;
        };
        let colors = self.view.colors;
        let dot = pick_dot(self.view.painter);
        let (color, note, about) = match note.as_str() {
            "needs your answer" => (
                colors.accent,
                "Claude asks you something",
                "Open it to answer.",
            ),
            "working" => (
                colors.label,
                "Claude is working on it",
                "You can do something else.",
            ),
            "stopped with an error" => (
                colors.accent,
                "It stopped with an error",
                "Open it to see why.",
            ),
            "in the background" => (
                colors.label,
                "It runs in the background",
                "Open it to look inside.",
            ),
            _ => (colors.label, "It is open in a tab", ""),
        };
        self.push_note(color, &format!("{dot} {note}"), about);
    }

    fn push_status(&mut self, chat: &Chat) {
        let warning = self.view.colors.age[1];
        self.push_live_note(chat);
        if let Some(days) = chat.days_left {
            let about = "Claude deletes old chats. Settings can keep them longer.";
            self.push_note(warning, &describe_days_left(days), about);
        }
        if chat.is_in_trash {
            self.push_note(warning, "You deleted this chat", "Enter brings it back.");
        }
        if chat.is_gone {
            let about = "What you typed is still here, Claude's answers are not.";
            self.push_note(warning, "This chat's file is gone", about);
        }
    }

    fn push_last_message(&mut self, chat: &Chat) {
        let Some(prompt) = chat.prompts.first() else {
            return;
        };
        self.push_blank();
        self.push(&self.view.fg(self.view.colors.dim), "You wrote last");
        self.push_wrapped(&self.view.fg(self.view.colors.text), prompt, 4);
    }

    fn push_choices(&mut self, most_lines: usize) {
        let picker = self.view.picker;
        let has_other_keys = picker.is_deleted_view
            || picker.is_selecting()
            || picker.is_asking()
            || picker.is_renaming();
        if has_other_keys || self.lines.len() + 7 > most_lines {
            return;
        }
        let colors = self.view.colors;
        let shown_count = match picker.is_directory_view() {
            true => 2,
            false => 5,
        };
        self.push_blank();
        self.push(&self.view.fg(colors.dim), "You can");
        for (words, key) in [
            ("Open it", "Enter"),
            ("Read, undo, transfer", "Ctrl+E"),
            ("Mark as favorite", "Ctrl+F"),
            ("Give it a name", "Ctrl+R"),
            ("Delete it", "Ctrl+X"),
        ]
        .into_iter()
        .take(shown_count)
        {
            let mut line = Line::new(self.view.painter, self.width);
            let words = format!("{words:<22}");
            remember_key(&format!("{words}{key}"), key);
            line.push(&self.view.fg(colors.text), &words);
            line.push(&self.view.fg(colors.dim), key);
            self.lines.push(line.finish());
        }
    }
}

pub(super) fn draw_manager_details(screen: &mut Screen, view: &View, area: Rect) {
    let hit = view.picker.find_selected_hit();
    let Some((hit, chat)) = hit.and_then(|hit| Some((hit, view.chats.get(hit.index)?))) else {
        return;
    };
    let mut pane = Pane::new(view, area);
    let title_style = format!("{}{BOLD}", view.fg(view.colors.accent));
    pane.push_wrapped(&title_style, &chat.title, 2);
    let age = format_age_phrase(view.now_ms, chat.ts_ms);
    pane.push(&view.fg(view.colors.dim), &format!("{}, {age}", chat.leaf));
    pane.push_status(chat);
    match hit.via {
        Via::Prompt(_) => pane.lines.extend(matched_prompt_lines(
            chat,
            &hit.via,
            &view.query.words,
            area.w,
            view.skin,
            view.painter,
        )),
        _ => pane.push_last_message(chat),
    }
    pane.push_choices(area.h);
    pane.draw(screen, area);
}

pub(super) fn draw_manager_folder(screen: &mut Screen, view: &View, area: Rect) {
    let picker = view.picker;
    let hit = picker.hits.get(picker.selected);
    let Some(folder) = hit.and_then(|hit| picker.folders.rows.get(hit.index)) else {
        return;
    };
    let mut pane = Pane::new(view, area);
    let (text, dim) = (view.fg(view.colors.text), view.fg(view.colors.dim));
    let title_style = format!("{}{BOLD}", view.fg(view.colors.accent));
    pane.push_wrapped(&title_style, split_leaf(&folder.dir).1, 2);
    pane.push_wrapped(&dim, &folder.dir, 3);
    pane.push_blank();
    if let Some(used_ms) = folder.last_ms {
        let age = format_age_phrase(view.now_ms, used_ms);
        pane.push(&text, &format!("You worked here {age}"));
        pane.push_blank();
    }
    let key = find_dir_key(&folder.dir);
    let here = view.chats.iter();
    let mut here: Vec<&Chat> = here.filter(|chat| find_dir_key(&chat.dir) == key).collect();
    here.sort_by_key(|chat| std::cmp::Reverse(chat.ts_ms));
    match here.is_empty() {
        true => pane.push(&text, "No chats here yet"),
        false => pane.push(&dim, "Chats in this folder"),
    }
    for chat in here.iter().take(6) {
        pane.push(&text, &chat.title);
    }
    pane.draw(screen, area);
}
