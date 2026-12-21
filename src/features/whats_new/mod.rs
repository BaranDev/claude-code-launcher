pub mod flow;
pub mod format;
pub mod once;

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::features::whats_new::format::push_release_body;
use crate::setup::update::parse_version;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::text;
use crate::updates::changelog::{
    EMBEDDED_CHANGELOG, Release, parse_changelog, pick_every_release, pick_releases,
};

const UPDATE_BUTTON: &str = "[ Update ]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhatsNewNeed {
    Skip,
    OnlyCurrent,
    Since(String),
    Everything,
}

pub struct WhatsNewPage {
    pub title: String,
    pub releases: Vec<Release>,
    pub can_update: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhatsNewExit {
    Closed,
    Update,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhatsNewStep {
    Stay,
    Redraw,
    Close,
    Update,
}

pub fn decide_whats_new(
    last_run_version: &str,
    is_welcome_done: bool,
    current: &str,
) -> WhatsNewNeed {
    if !is_welcome_done || last_run_version == current {
        return WhatsNewNeed::Skip;
    }
    let (Some(last), Some(now)) = (parse_version(last_run_version), parse_version(current)) else {
        return WhatsNewNeed::OnlyCurrent;
    };
    if last >= now {
        return WhatsNewNeed::Skip;
    }
    WhatsNewNeed::Since(last_run_version.to_string())
}

fn pick_for_need(need: &WhatsNewNeed, changelog: &[Release], current: &str) -> Vec<Release> {
    match need {
        WhatsNewNeed::Since(version) => pick_releases(changelog, Some(version), current),
        WhatsNewNeed::Everything => pick_every_release(changelog, current),
        WhatsNewNeed::Skip | WhatsNewNeed::OnlyCurrent => pick_releases(changelog, None, current),
    }
}

pub fn build_whats_new_page(need: &WhatsNewNeed, current: &str, can_update: bool) -> WhatsNewPage {
    let changelog = parse_changelog(EMBEDDED_CHANGELOG);
    WhatsNewPage {
        title: format!("What's new in claude-launcher {current}"),
        releases: pick_for_need(need, &changelog, current),
        can_update,
        error: None,
    }
}

pub fn show_current_whats_new(session: &mut Session, colors: &Colors, painter: &Painter) {
    let page = build_whats_new_page(&WhatsNewNeed::Everything, env!("CARGO_PKG_VERSION"), false);
    run_whats_new(session, &page, colors, painter);
}

fn push_release(rows: &mut Rows, painter: &Painter, colors: &Colors, release: &Release) {
    rows.push_heading(&release.version);
    push_release_body(rows, painter, colors, release);
}

fn build_rows<'a>(
    page: &WhatsNewPage,
    painter: &'a Painter,
    colors: &'a Colors,
    columns: usize,
) -> Rows<'a> {
    let mut rows = Rows::new(painter, colors, columns);
    if page.releases.is_empty() {
        rows.push_wrapped(
            colors.text,
            "",
            "See every release at https://github.com/BaranDev/claude-code-launcher/releases",
        );
        if let Some(error) = &page.error {
            rows.push_wrapped(
                colors.dim,
                "",
                &format!("Could not load the changelog ({error})."),
            );
        }
        return rows;
    }
    for (index, release) in page.releases.iter().enumerate() {
        if index > 0 {
            rows.push_blank();
        }
        push_release(&mut rows, painter, colors, release);
    }
    rows
}

pub fn list_whats_new_actions(page: &WhatsNewPage) -> Vec<ActionGroup> {
    let mut read = vec![
        ActionItem::on_bar("Up/Down", "scroll"),
        ActionItem::new("PageUp/PageDown", "scroll faster"),
        ActionItem::new("wheel", "scroll"),
        ActionItem::on_bar("Esc", "close"),
        ActionItem::new("Enter", "close"),
    ];
    if page.can_update {
        read.insert(0, ActionItem::new("u", "update"));
    }
    vec![
        ActionGroup::new("Read", read),
        ActionGroup::new("Screen", vec![ActionItem::on_bar("ctrl+k", "actions")]),
    ]
}

fn describe_footer(page: &WhatsNewPage) -> String {
    let bar = describe_bar(&list_bar_items(&list_whats_new_actions(page)));
    match page.can_update {
        true => format!("{UPDATE_BUTTON}   {bar}"),
        false => bar,
    }
}

pub fn place_whats_new_box(
    page: &WhatsNewPage,
    scroll: usize,
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "what's new page");
    }
    let rows = build_rows(page, painter, colors, size.0);
    let footer_text = describe_footer(page);
    let footer = Footer {
        text: &footer_text,
        color: colors.dim,
    };
    let label = format!(" {} ", page.title);
    place_box(
        painter,
        colors,
        size,
        &label,
        &rows,
        Window::Offset(scroll),
        &footer,
    )
}

#[cfg(test)]
pub(super) fn render_whats_new(
    page: &WhatsNewPage,
    scroll: usize,
    size: (u16, u16),
    colors: &Colors,
    painter: &Painter,
) -> Vec<String> {
    let size = (usize::from(size.0), usize::from(size.1));
    place_whats_new_box(page, scroll, size, colors, painter).rows
}

fn scroll_by(scroll: &mut usize, step: isize) -> WhatsNewStep {
    *scroll = scroll.saturating_add_signed(step);
    WhatsNewStep::Redraw
}

pub fn handle_whats_new_key(
    page: &WhatsNewPage,
    scroll: &mut usize,
    key: KeyEvent,
) -> WhatsNewStep {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return match key.code {
            KeyCode::Char('c') => WhatsNewStep::Close,
            _ => WhatsNewStep::Stay,
        };
    }
    match key.code {
        KeyCode::Esc | KeyCode::Enter => WhatsNewStep::Close,
        KeyCode::Up => scroll_by(scroll, -1),
        KeyCode::Down => scroll_by(scroll, 1),
        KeyCode::PageUp => scroll_by(scroll, -10),
        KeyCode::PageDown => scroll_by(scroll, 10),
        KeyCode::Char('u') if page.can_update => WhatsNewStep::Update,
        _ => WhatsNewStep::Stay,
    }
}

pub fn handle_whats_new_click(
    page: &WhatsNewPage,
    size: (usize, usize),
    scroll: usize,
    col: u16,
    row: u16,
    colors: &Colors,
    painter: &Painter,
) -> WhatsNewStep {
    if !page.can_update || is_too_small(size) {
        return WhatsNewStep::Stay;
    }
    let placed = place_whats_new_box(page, scroll, size, colors, painter);
    let button_row = placed.top + placed.rows.len() - 2;
    let button_left = placed.left + 2;
    let is_on_button = usize::from(row) == button_row
        && (button_left..button_left + text::width(UPDATE_BUTTON)).contains(&usize::from(col));
    match is_on_button {
        true => WhatsNewStep::Update,
        false => WhatsNewStep::Stay,
    }
}

pub fn run_whats_new(
    session: &mut Session,
    page: &WhatsNewPage,
    colors: &Colors,
    painter: &Painter,
) -> WhatsNewExit {
    let opened_size = session.size();
    let mut scroll = 0;
    let mut needs_draw = true;
    let mut actions = ActionsBox::default();
    loop {
        if session.size() != opened_size {
            return WhatsNewExit::Closed;
        }
        if needs_draw {
            let placed = place_whats_new_box(page, scroll, opened_size, colors, painter);
            scroll = placed.start;
            session.clear();
            session.draw_block(&placed.rows, placed.left, placed.top);
            let groups = list_whats_new_actions(page);
            draw_actions_box(session, &actions, &groups, opened_size, colors, painter);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_whats_new_actions(page);
        if let Some(actions_step) = actions.take_input(&received, &groups, opened_size.1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => handle_whats_new_key(page, &mut scroll, key),
            Input::Wheel(step) => scroll_by(&mut scroll, isize::from(step)),
            Input::Resize(..) => WhatsNewStep::Close,
            Input::Click { col, row } => {
                handle_whats_new_click(page, opened_size, scroll, col, row, colors, painter)
            }
        };
        match step {
            WhatsNewStep::Stay => {}
            WhatsNewStep::Redraw => needs_draw = true,
            WhatsNewStep::Close => return WhatsNewExit::Closed,
            WhatsNewStep::Update => return WhatsNewExit::Update,
        }
    }
}

#[cfg(test)]
mod every_tests;
#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod tests;
