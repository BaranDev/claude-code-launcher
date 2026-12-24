use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use super::list_screen::Stage;
use super::text_input::ask_text;
use crate::color::Rgb;
use crate::features::details::find_matched_letters;
use crate::features::panel::{build_rule, build_title, push_keys};
use crate::skin::Colors;
use crate::term::input::{Input, poll_input};
use crate::term::{BOLD, Mark, Painter};
use crate::text::{self, fold_case};
use crate::ui::{Line, Screen};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineKind {
    You,
    YourText,
    Claude,
    File,
    #[default]
    Text,
    Heading,
    Code,
    Note,
    Added,
    Removed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewLine {
    pub kind: LineKind,
    pub text: String,
    pub side: String,
}

pub struct TextView<'a> {
    pub title: String,
    pub about: String,
    pub jump_name: &'a str,
    pub widest: usize,
    pub source: &'a dyn Fn(usize, bool) -> Vec<ViewLine>,
    pub has_files: bool,
    pub start_word: Option<String>,
    pub start_line: &'a dyn Fn(usize) -> usize,
    pub enter_label: &'a str,
    pub keys: Vec<(char, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewEnd {
    Closed,
    Enter,
    Key(char),
}

pub fn wrap_into(lines: &mut Vec<ViewLine>, kind: LineKind, body: &str, width: usize) {
    for source in body.lines() {
        let source = source.replace('\t', "    ");
        let parts = match text::width(&source) <= width {
            true => vec![source],
            false => text::wrap(&source, width, usize::MAX),
        };
        lines.extend(parts.into_iter().map(|text| ViewLine {
            kind,
            text,
            ..ViewLine::default()
        }));
    }
}

fn pick_style(kind: LineKind, colors: &Colors, painter: &Painter) -> String {
    let bold = |color: Rgb| format!("{}{BOLD}", painter.fg(color));
    match kind {
        LineKind::You | LineKind::File => bold(colors.accent),
        LineKind::Claude => bold(colors.label),
        LineKind::Heading => bold(colors.text),
        LineKind::Code => painter.fg(colors.label),
        LineKind::Text | LineKind::YourText => painter.fg(colors.text),
        LineKind::Note => painter.fg(colors.dim),
        LineKind::Added => painter.fg(Rgb(120, 200, 120)),
        LineKind::Removed => painter.fg(Rgb(225, 110, 110)),
    }
}

pub fn find_next_line(
    lines: &[ViewLine],
    from: usize,
    step: isize,
    is_wanted: impl Fn(&ViewLine) -> bool,
) -> Option<usize> {
    (1..=lines.len() as isize)
        .map_while(|distance| from.checked_add_signed(step * distance))
        .take_while(|index| *index < lines.len())
        .find(|index| is_wanted(&lines[*index]))
}

fn has_word(line: &ViewLine, word: &str) -> bool {
    !word.is_empty() && fold_case(&line.text).contains(word)
}

fn is_jump_target(line: &ViewLine) -> bool {
    matches!(line.kind, LineKind::You | LineKind::File)
}

struct Page {
    left: usize,
    column: usize,
    above: usize,
    height: usize,
    is_roomy: bool,
}

impl Page {
    fn measure((width, height): (usize, usize), widest: usize) -> Page {
        let is_roomy = height >= 16;
        let column = width.saturating_sub(4).min(widest).max(8);
        let chrome = if is_roomy { 6 } else { 2 };
        Page {
            left: width.saturating_sub(column) / 2,
            column,
            above: if is_roomy { 4 } else { 1 },
            height: height.saturating_sub(chrome).max(1),
            is_roomy,
        }
    }

    fn text_width(&self) -> usize {
        self.column.saturating_sub(4)
    }
}

struct Reading {
    lines: Vec<ViewLine>,
    top: usize,
    word: String,
    shows_files: bool,
}

fn build_content_line(stage: &Stage, content: &ViewLine, word: &str, column: usize) -> String {
    let (colors, painter) = (stage.colors, stage.painter);
    let mut line = Line::new(painter, column);
    let is_yours = matches!(content.kind, LineKind::You | LineKind::YourText);
    if is_yours {
        line = line.on_background(colors.highlight_bg);
        line.push(&painter.fg(colors.accent), &painter.glyph(Mark::Bar));
    }
    line.pad_to(3);
    let found_style = format!("{}\x1b[4m{BOLD}", painter.fg(colors.accent));
    let letters = find_matched_letters(&content.text, &[word.to_string()]);
    let room = line.count_free_cells();
    let style = pick_style(content.kind, colors, painter);
    line.push_marked([&style, &found_style], &content.text, &letters, room);
    if line.count_free_cells() > text::width(&content.side) + 1 {
        line.pad_to(column - text::width(&content.side) - 1);
        line.push(&painter.fg(colors.dim), &content.side);
    }
    line.finish()
}

fn list_keys(view: &TextView, reading: &Reading) -> String {
    let mut keys = vec!["Up/Down scroll".to_string(), "Esc back".to_string()];
    match (reading.word.is_empty(), view.enter_label.is_empty()) {
        (false, _) => keys.push("Enter next match".to_string()),
        (true, false) => keys.push(format!("Enter {}", view.enter_label)),
        (true, true) => {}
    }
    keys.push(format!("n next {}", view.jump_name));
    keys.push("/ find".to_string());
    if view.has_files {
        let verb = if reading.shows_files { "hide" } else { "show" };
        keys.push(format!("f {verb} files"));
    }
    let own = view.keys.iter();
    keys.extend(own.map(|(letter, label)| format!("{letter} {label}")));
    keys.join("   ")
}

fn build_head(stage: &Stage, view: &TextView, reading: &Reading, page: &Page) -> Vec<String> {
    let (colors, painter) = (stage.colors, stage.painter);
    let share = match reading.lines.len().saturating_sub(page.height) {
        0 => 100,
        last => (reading.top * 100 / last).min(100),
    };
    let mut head = Line::new(painter, page.column);
    head.push_painted(&build_title(painter, colors, page.column - 6, &view.title));
    head.pad_to(page.column - 5);
    head.push(&painter.fg(colors.dim), &format!("{share:>3}%"));
    let blank = || Line::new(painter, page.column).finish();
    if !page.is_roomy {
        return vec![head.finish()];
    }
    let mut about = Line::new(painter, page.column);
    about.push(&painter.fg(colors.dim), &view.about);
    vec![blank(), head.finish(), about.finish(), blank()]
}

fn draw_view(stage: &mut Stage, view: &TextView, reading: &Reading, page: &Page) {
    let (width, height) = stage.session.size();
    let mut screen = Screen::new(width, height);
    for (row, line) in build_head(stage, view, reading, page)
        .into_iter()
        .enumerate()
    {
        screen.put(page.left, row, page.column, line);
    }
    let shown = reading.lines.iter().skip(reading.top).take(page.height);
    for (offset, content) in shown.enumerate() {
        let line = build_content_line(stage, content, &reading.word, page.column);
        screen.put(page.left, page.above + offset, page.column, line);
    }
    let (colors, painter) = (stage.colors, stage.painter);
    let margin = page.left.min(3);
    let foot_w = width.saturating_sub(2 * margin);
    if page.is_roomy {
        let rule = build_rule(painter, colors, foot_w, 0);
        screen.put(margin, height - 2, foot_w, rule);
    }
    let mut foot = Line::new(painter, foot_w);
    push_keys(&mut foot, painter, colors, &list_keys(view, reading));
    screen.put_line(margin, height.saturating_sub(1), foot);
    let rows = screen.into_lines();
    stage.session.draw_rows(&rows, 0);
    stage.session.backdrop = rows;
}

fn toggle_files(view: &TextView, reading: &mut Reading, width: usize) {
    let passed = reading.lines.iter().take(reading.top + 1);
    let seen = passed.filter(|line| is_jump_target(line)).count();
    reading.shows_files = !reading.shows_files;
    reading.lines = (view.source)(width, reading.shows_files);
    let targets = reading.lines.iter().enumerate();
    reading.top = targets
        .filter(|(_, line)| is_jump_target(line))
        .nth(seen.saturating_sub(1))
        .map_or(0, |(index, _)| index);
}

fn find_word(stage: &mut Stage, reading: &mut Reading) {
    let question = ["What are you looking for?".to_string()];
    let typed = ask_text(stage, "Find", &question, "");
    reading.word = fold_case(&typed.unwrap_or_default());
    let (lines, word) = (&reading.lines, &reading.word);
    reading.top = find_next_line(lines, reading.top, 1, |line| has_word(line, word))
        .or_else(|| lines.iter().position(|line| has_word(line, word)))
        .unwrap_or(reading.top);
}

pub fn run_text_view(stage: &mut Stage, view: &TextView) -> ViewEnd {
    let behind = std::mem::take(&mut stage.session.backdrop);
    stage.session.clear();
    let end = read_until_closed(stage, view);
    stage.session.backdrop = behind;
    end
}

fn read_until_closed(stage: &mut Stage, view: &TextView) -> ViewEnd {
    let mut size = stage.session.size();
    let mut page = Page::measure(size, view.widest);
    let mut reading = Reading {
        lines: (view.source)(page.text_width(), false),
        top: (view.start_line)(page.text_width()),
        word: fold_case(view.start_word.as_deref().unwrap_or_default()),
        shows_files: false,
    };
    let mut needs_draw = true;
    loop {
        let current = stage.session.size();
        if current != size {
            let share = reading.top as f64 / reading.lines.len().max(1) as f64;
            size = current;
            page = Page::measure(size, view.widest);
            reading.lines = (view.source)(page.text_width(), reading.shows_files);
            reading.top = (share * reading.lines.len() as f64) as usize;
            stage.session.clear();
            needs_draw = true;
        }
        let last = reading.lines.len().saturating_sub(page.height);
        reading.top = reading.top.min(last);
        if needs_draw {
            draw_view(stage, view, &reading, &page);
        }
        needs_draw = true;
        let key = match poll_input(Duration::from_millis(500)) {
            Some(Input::Key(key)) => key,
            Some(Input::Wheel(step)) => {
                reading.top = reading.top.saturating_add_signed(3 * isize::from(step));
                continue;
            }
            Some(_) => continue,
            None => {
                needs_draw = false;
                continue;
            }
        };
        let has_control = key.modifiers.contains(KeyModifiers::CONTROL);
        let top = reading.top;
        match key.code {
            KeyCode::Esc => return ViewEnd::Closed,
            KeyCode::Char('c' | 'q') if has_control => return ViewEnd::Closed,
            KeyCode::Up => reading.top = top.saturating_sub(1),
            KeyCode::Down => reading.top += 1,
            KeyCode::PageUp => reading.top = top.saturating_sub(page.height),
            KeyCode::PageDown | KeyCode::Char(' ') => reading.top += page.height,
            KeyCode::Home => reading.top = 0,
            KeyCode::End => reading.top = last,
            KeyCode::Char('n') => {
                let next = find_next_line(&reading.lines, top, 1, is_jump_target);
                reading.top = next.unwrap_or(top);
            }
            KeyCode::Char('p') => {
                let previous = find_next_line(&reading.lines, top, -1, is_jump_target);
                reading.top = previous.unwrap_or(0);
            }
            KeyCode::Char('f') if view.has_files => {
                toggle_files(view, &mut reading, page.text_width());
            }
            KeyCode::Char('/') => find_word(stage, &mut reading),
            KeyCode::Enter if !reading.word.is_empty() => {
                let is_match = |line: &ViewLine| has_word(line, &reading.word);
                let next = find_next_line(&reading.lines, top, 1, is_match);
                reading.top = next.unwrap_or(top);
            }
            KeyCode::Enter if !view.enter_label.is_empty() => return ViewEnd::Enter,
            KeyCode::Char(letter) if view.keys.iter().any(|(key, _)| *key == letter) => {
                return ViewEnd::Key(letter);
            }
            _ => needs_draw = false,
        }
    }
}
