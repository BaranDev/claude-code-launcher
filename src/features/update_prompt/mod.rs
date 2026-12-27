pub mod run;

use std::ops::Range;
use std::path::Path;

use crossterm::event::KeyCode;

use crate::features::actions::{ActionGroup, ActionItem, describe_bar, list_bar_items};
use crate::features::panel::push_keys;
use crate::features::whats_new::WhatsNewPage;
use crate::settings::{Settings, describe_save_failure};
use crate::setup::update::{InstallKind, describe_manual_update};
use crate::skin::Colors;
use crate::term::{BOLD, Painter};
use crate::text;
use crate::ui::{BoxStyle, Line, Rect, Screen};
use crate::updates::changelog::{parse_changelog, pick_releases};

const BOX_WIDTH: usize = 64;
const BUTTON_ROW: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptChoice {
    Update,
    ReadChangelog,
    Later,
    Skip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptState {
    pub latest: String,
    pub selected: usize,
    pub can_update: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptStep {
    Stay,
    Redraw,
    Choose(PromptChoice),
}

impl PromptState {
    pub fn new(latest: String, kind: InstallKind) -> PromptState {
        PromptState {
            latest,
            selected: 0,
            can_update: matches!(
                kind,
                InstallKind::Installer | InstallKind::Npm | InstallKind::Npx
            ),
        }
    }
}

fn list_choices(can_update: bool) -> Vec<PromptChoice> {
    let rest = [
        PromptChoice::ReadChangelog,
        PromptChoice::Later,
        PromptChoice::Skip,
    ];
    match can_update {
        true => [PromptChoice::Update].into_iter().chain(rest).collect(),
        false => rest.to_vec(),
    }
}

fn describe_choice(choice: PromptChoice, latest: &str) -> String {
    match choice {
        PromptChoice::Update => "[ Update ]".to_string(),
        PromptChoice::ReadChangelog => "[ Read changelog ]".to_string(),
        PromptChoice::Later => "[ Later ]".to_string(),
        PromptChoice::Skip => format!("[ Skip {latest} ]"),
    }
}

pub fn find_button_spans(state: &PromptState) -> Vec<(PromptChoice, Range<usize>)> {
    let mut start = 2;
    list_choices(state.can_update)
        .into_iter()
        .map(|choice| {
            let end = start + text::width(&describe_choice(choice, &state.latest));
            let span = (choice, start..end);
            start = end + 2;
            span
        })
        .collect()
}

fn move_selection(state: &mut PromptState, step: isize) -> PromptStep {
    let count = list_choices(state.can_update).len() as isize;
    state.selected = (state.selected as isize + step).rem_euclid(count) as usize;
    PromptStep::Redraw
}

fn choose_selected(state: &PromptState) -> PromptStep {
    let choices = list_choices(state.can_update);
    PromptStep::Choose(choices[state.selected.min(choices.len() - 1)])
}

pub fn handle_prompt_key(state: &mut PromptState, key: KeyCode) -> PromptStep {
    match key {
        KeyCode::Esc => PromptStep::Choose(PromptChoice::Later),
        KeyCode::Enter => choose_selected(state),
        KeyCode::Left => move_selection(state, -1),
        KeyCode::Right | KeyCode::Tab => move_selection(state, 1),
        KeyCode::Char('u') if state.can_update => PromptStep::Choose(PromptChoice::Update),
        _ => PromptStep::Stay,
    }
}

pub fn handle_prompt_click(state: &PromptState, column: u16, row: u16, area: Rect) -> PromptStep {
    if usize::from(row) != area.y + BUTTON_ROW {
        return PromptStep::Stay;
    }
    let clicked = usize::from(column).checked_sub(area.x);
    find_button_spans(state)
        .into_iter()
        .find(|(_, span)| clicked.is_some_and(|offset| span.contains(&offset)))
        .map_or(PromptStep::Stay, |(choice, _)| PromptStep::Choose(choice))
}

fn build_button_line<'a>(
    state: &PromptState,
    colors: &Colors,
    painter: &'a Painter,
    width: usize,
) -> Line<'a> {
    let mut line = Line::new(painter, width);
    let choices = list_choices(state.can_update);
    for (index, choice) in choices.iter().enumerate() {
        let is_selected = index == state.selected;
        let style = match is_selected {
            true => format!(
                "{}{}{BOLD}",
                painter.bg(colors.highlight_bg),
                painter.fg(colors.accent)
            ),
            false => painter.fg(colors.text),
        };
        line.push(&style, &describe_choice(*choice, &state.latest));
        line.push(&painter.fg(colors.dim), "  ");
    }
    line
}

fn put_text(screen: &mut Screen, painter: &Painter, color: &str, row: usize, content: &str) {
    let mut line = Line::new(painter, BOX_WIDTH - 4);
    line.push(color, content);
    screen.put_line(2, row, line);
}

pub fn render_update_prompt(
    state: &PromptState,
    kind: InstallKind,
    colors: &Colors,
    painter: &Painter,
) -> Vec<String> {
    build_prompt_rows(state, kind, colors, painter, None)
}

pub fn render_fetching_prompt(
    state: &PromptState,
    kind: InstallKind,
    colors: &Colors,
    painter: &Painter,
) -> Vec<String> {
    build_prompt_rows(
        state,
        kind,
        colors,
        painter,
        Some("Fetching the changelog..."),
    )
}

fn build_prompt_rows(
    state: &PromptState,
    kind: InstallKind,
    colors: &Colors,
    painter: &Painter,
    status: Option<&str>,
) -> Vec<String> {
    let manual = match state.can_update {
        true => Vec::new(),
        false => text::wrap(&describe_manual_update(kind), BOX_WIDTH - 4, usize::MAX),
    };
    let footer_row = BUTTON_ROW + 2 + manual.len();
    let height = footer_row + 2;
    let mut screen = Screen::new(BOX_WIDTH, height);
    let style = BoxStyle {
        border: colors.border_details,
        label: " Update available ",
        label_color: colors.label,
    };
    let rect = Rect {
        x: 0,
        y: 0,
        w: BOX_WIDTH,
        h: height,
    };
    screen.draw_box(painter, rect, &style);
    let heading = format!("{}{BOLD}", painter.fg(colors.label));
    put_text(
        &mut screen,
        painter,
        &heading,
        1,
        &format!("claude-launcher {} is out", state.latest),
    );
    put_text(
        &mut screen,
        painter,
        &painter.fg(colors.text),
        2,
        &format!("You have {}.", env!("CARGO_PKG_VERSION")),
    );
    if let Some(status) = status {
        put_text(&mut screen, painter, &painter.fg(colors.dim), 3, status);
    }
    let buttons = build_button_line(state, colors, painter, BOX_WIDTH - 4);
    screen.put_line(2, BUTTON_ROW, buttons);
    for (offset, part) in manual.iter().enumerate() {
        put_text(
            &mut screen,
            painter,
            &painter.fg(colors.dim),
            BUTTON_ROW + 2 + offset,
            part,
        );
    }
    let bar = describe_bar(&list_bar_items(&list_update_prompt_actions(state)));
    let mut keys = Line::new(painter, BOX_WIDTH - 4);
    push_keys(&mut keys, painter, colors, &bar);
    screen.put_line(2, footer_row, keys);
    screen.into_lines()
}

pub fn list_update_prompt_actions(state: &PromptState) -> Vec<ActionGroup> {
    let mut choose = vec![
        ActionItem::new("←→ tab", "choose"),
        ActionItem::on_bar("enter", "confirm"),
        ActionItem::on_bar("esc", "later"),
    ];
    if state.can_update {
        choose.push(ActionItem::new("u", "update"));
    }
    vec![
        ActionGroup::new("Choose", choose),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

pub fn find_prompt_rect(height: usize, size: (usize, usize)) -> Rect {
    let width = BOX_WIDTH.min(size.0);
    Rect {
        x: (size.0 - width) / 2,
        y: size.1.saturating_sub(height) / 2,
        w: width,
        h: height,
    }
}

pub fn is_prompt_too_small(height: usize, size: (usize, usize)) -> bool {
    size.0 < BOX_WIDTH || size.1 < height
}

pub fn build_changelog_page(
    latest: &str,
    current: &str,
    can_update: bool,
    fetch: impl FnOnce(&str) -> Result<String, String>,
) -> WhatsNewPage {
    let title = format!("What's new in claude-launcher {latest}");
    match fetch(latest) {
        Ok(changelog) => WhatsNewPage {
            title,
            releases: pick_releases(&parse_changelog(&changelog), Some(current), latest),
            can_update,
            error: None,
        },
        Err(error) => WhatsNewPage {
            title,
            releases: Vec::new(),
            can_update,
            error: Some(error),
        },
    }
}

pub fn save_skipped_version(
    settings: &mut Settings,
    latest: &str,
    launcher_dir: &Path,
) -> Option<String> {
    settings.skip_version = latest.to_string();
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

#[cfg(test)]
mod tests;
