use std::path::{MAIN_SEPARATOR_STR, Path};
use std::time::Duration;

use crossterm::event::{KeyCode, KeyModifiers};

use super::list_screen::{ListScreen, Stage, place_list, run_list};
use crate::app::find_home_dir;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use crate::features::picker::folders::{FolderList, find_dir_key};
use crate::term::input::{Input, poll_input};
use crate::text;

pub fn show_message(stage: &mut Stage, title: &str, lines: Vec<String>) {
    run_list(stage, &ListScreen::new(title, lines, Vec::new()), 0);
}

pub fn draw_wait(stage: &mut Stage, title: &str, line: String) {
    let screen = ListScreen::new(title, vec![line], Vec::new());
    let title = stage.name_screen(title);
    let size = stage.session.size();
    let placed = place_list(&screen, &title, 0, size, stage.colors, stage.painter);
    draw_over_backdrop(stage.session, &placed);
}

struct Question<'a> {
    title: &'a str,
    lines: &'a [String],
    typed: String,
    folders: Option<FolderList>,
    chosen: Option<usize>,
}

impl Question<'_> {
    fn list_suggestions(&self) -> Vec<&str> {
        let typed = find_dir_key(&self.typed);
        let rows = self.folders.iter().flat_map(|folders| &folders.rows);
        rows.map(|row| row.dir.as_str())
            .filter(|dir| find_dir_key(dir) != typed)
            .take(6)
            .collect()
    }

    fn look_up(&mut self) {
        let Some(folders) = &mut self.folders else {
            return;
        };
        folders.refresh(&[], &self.typed, &find_home_dir().unwrap_or_default());
        self.chosen = None;
    }

    fn move_choice(&mut self, step: isize) {
        let count = self.list_suggestions().len() as isize;
        if count == 0 {
            return;
        }
        let from = self
            .chosen
            .map_or(if step > 0 { -1 } else { 0 }, |at| at as isize);
        self.chosen = Some((from + step).rem_euclid(count) as usize);
    }

    fn take_suggestion(&mut self) {
        let taken = self
            .list_suggestions()
            .get(self.chosen.unwrap_or(0))
            .copied();
        let taken = taken.unwrap_or(&self.typed).to_string();
        let is_open = taken.is_empty() || taken.ends_with(['/', '\\']);
        let end = match !is_open && Path::new(&taken).is_dir() {
            true => MAIN_SEPARATOR_STR,
            false => "",
        };
        self.typed = format!("{taken}{end}");
        self.look_up();
    }

    fn list_keys(&self) -> &'static str {
        match self.list_suggestions().is_empty() {
            true => "Enter ok   Esc back",
            false => "Enter ok   Tab fill in   Up/Down pick   Esc back",
        }
    }
}

fn draw_question(stage: &mut Stage, question: &Question) -> PlacedBox {
    let size = stage.session.size();
    let (colors, painter) = (stage.colors, stage.painter);
    if is_too_small(size) {
        let placed = place_too_small_message(painter, colors, size.0, question.title);
        draw_over_backdrop(stage.session, &placed);
        return placed;
    }
    let mut rows = Rows::new(painter, colors, size.0);
    for line in question.lines {
        rows.push_hanging(colors.text, "", line);
    }
    rows.push_blank();
    if question.chosen.is_none() {
        rows.mark_focus();
    }
    let mut line = rows.start_line();
    line.push(&rows.style(colors.pointer), "› ");
    let room = line.count_free_cells().saturating_sub(1);
    let typed = text::keep_path_end(&question.typed, room);
    line.push(&rows.style(colors.accent), &typed);
    line.push(&rows.style(colors.pointer), "_");
    rows.push_line(line);
    let suggestions = question.list_suggestions();
    if question.folders.is_some() {
        rows.push_blank();
    }
    for (index, dir) in suggestions.iter().enumerate() {
        let mut line = rows.start_choice(question.chosen == Some(index));
        let shown = text::keep_path_end(dir, line.count_free_cells());
        line.push(&rows.style(colors.dim), &shown);
        rows.push_line(line);
    }
    let placed = place_box(
        painter,
        colors,
        size,
        &stage.name_screen(question.title),
        &rows,
        Window::Follow,
        &Footer::with_keys(question.list_keys()),
    );
    draw_over_backdrop(stage.session, &placed);
    placed
}

pub fn ask_text(stage: &mut Stage, title: &str, lines: &[String], first: &str) -> Option<String> {
    ask(
        stage,
        Question {
            title,
            lines,
            typed: first.to_string(),
            folders: None,
            chosen: None,
        },
    )
}

pub fn ask_path(
    stage: &mut Stage,
    title: &str,
    lines: &[String],
    first: &str,
    folders: FolderList,
) -> Option<String> {
    ask(
        stage,
        Question {
            title,
            lines,
            typed: first.to_string(),
            folders: Some(folders),
            chosen: None,
        },
    )
}

fn ask(stage: &mut Stage, mut question: Question) -> Option<String> {
    let mut needs_draw = true;
    let mut placed = PlacedBox::default();
    question.look_up();
    let mut is_stale = false;
    loop {
        if needs_draw {
            placed = draw_question(stage, &question);
        }
        needs_draw = true;
        let wait = Duration::from_millis(if is_stale { 200 } else { 500 });
        let key = match poll_input(wait) {
            Some(Input::Key(key)) => key,
            Some(Input::Resize(..)) => continue,
            Some(Input::Click { col, row }) if placed.find_choice(col, row).is_some() => {
                question.chosen = placed.find_choice(col, row);
                question.take_suggestion();
                is_stale = true;
                continue;
            }
            Some(_) => {
                needs_draw = false;
                continue;
            }
            None => {
                needs_draw = is_stale;
                if std::mem::take(&mut is_stale) {
                    question.look_up();
                }
                continue;
            }
        };
        let has_control = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        is_stale = question.folders.is_some();
        match key.code {
            KeyCode::Esc => return None,
            KeyCode::Char('c' | 'q') if has_control => return None,
            KeyCode::Enter if question.chosen.is_some() => question.take_suggestion(),
            KeyCode::Enter => {
                let typed = question.typed.trim().to_string();
                return Some(typed).filter(|text| !text.is_empty());
            }
            KeyCode::Tab if question.folders.is_some() => question.take_suggestion(),
            KeyCode::Up | KeyCode::Down => {
                question.move_choice(if key.code == KeyCode::Up { -1 } else { 1 });
                is_stale = false;
            }
            KeyCode::Backspace => {
                question.typed.pop();
            }
            KeyCode::Char('u') if has_control => question.typed.clear(),
            KeyCode::Char(letter) if !has_control => question.typed.push(letter),
            _ => needs_draw = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_suggested_and_filled_in_step_by_step() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("shop-old")).unwrap();
        std::fs::create_dir_all(root.path().join("shop-new").join("src")).unwrap();
        std::fs::write(root.path().join("shop.txt"), "").unwrap();
        std::fs::write(root.path().join("shop.tar.gz"), "").unwrap();
        let ask_about = |takes_packs| {
            let mut question = Question {
                title: "",
                lines: &[],
                typed: root.path().join("sho").display().to_string(),
                folders: Some(FolderList::new().with_packs(takes_packs)),
                chosen: None,
            };
            question.look_up();
            question
        };
        assert_eq!(ask_about(true).list_suggestions().len(), 3);
        let mut question = ask_about(false);
        assert_eq!(question.list_suggestions().len(), 2);
        question.move_choice(1);
        question.move_choice(1);
        assert_eq!(question.chosen, Some(1));
        question.move_choice(1);
        question.take_suggestion();
        let new_shop = root.path().join("shop-new").display().to_string();
        assert_eq!(question.typed, format!("{new_shop}{MAIN_SEPARATOR_STR}"));
        question.take_suggestion();
        assert!(question.typed.contains("src"), "{}", question.typed);
        assert!(question.list_suggestions().is_empty());
    }
}
