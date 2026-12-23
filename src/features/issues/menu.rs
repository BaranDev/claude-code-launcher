use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent};

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{
    ActionGroup, ActionItem, ActionsBox, ActionsStep, describe_bar, list_bar_items,
};
use crate::features::issues::form::IssueChoice;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, draw_over_backdrop, is_too_small, place_box,
    place_too_small_message,
};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

const CHOICES: [IssueChoice; 2] = [IssueChoice::ReportBug, IssueChoice::RequestFeature];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IssuesMenu {
    pub selected: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssuesStep {
    Stay,
    Redraw,
    Close,
    Pick(IssueChoice),
}

pub fn find_choice_label(choice: IssueChoice) -> &'static str {
    match choice {
        IssueChoice::ReportBug => "Report a bug",
        IssueChoice::RequestFeature => "Request a feature",
    }
}

fn move_selection(menu: &mut IssuesMenu, step: isize) -> IssuesStep {
    let count = CHOICES.len() as isize;
    menu.selected = (menu.selected as isize + step).rem_euclid(count) as usize;
    IssuesStep::Redraw
}

pub fn handle_issues_key(menu: &mut IssuesMenu, key: KeyEvent) -> IssuesStep {
    match key.code {
        KeyCode::Esc => IssuesStep::Close,
        KeyCode::Up => move_selection(menu, -1),
        KeyCode::Down => move_selection(menu, 1),
        KeyCode::Enter => IssuesStep::Pick(CHOICES[menu.selected]),
        _ => IssuesStep::Stay,
    }
}

pub fn list_issues_actions() -> Vec<ActionGroup> {
    vec![
        ActionGroup::new("Move", vec![ActionItem::on_bar("Up/Down", "move")]),
        ActionGroup::new("Choose", vec![ActionItem::on_bar("Enter", "choose")]),
        ActionGroup::new(
            "Screen",
            vec![
                ActionItem::on_bar("Esc", "back"),
                ActionItem::on_bar("ctrl+k", "actions"),
            ],
        ),
    ]
}

pub fn place_issues_box(
    menu: &IssuesMenu,
    size: (usize, usize),
    colors: &Colors,
    painter: &Painter,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(painter, colors, size.0, "issues menu");
    }
    let mut rows = Rows::new(painter, colors, size.0);
    rows.push_about(
        "Opens a GitHub form in your browser. Nothing is sent until you press submit there.",
    );
    for (index, choice) in CHOICES.iter().enumerate() {
        let mut line = rows.start_choice(index == menu.selected);
        line.push(&rows.style(colors.text), find_choice_label(*choice));
        rows.push_line(line);
    }
    let bar = describe_bar(&list_bar_items(&list_issues_actions()));
    place_box(
        painter,
        colors,
        size,
        "Settings › Report a bug or ask for a feature",
        &rows,
        Window::Offset(0),
        &Footer::with_keys(&bar),
    )
}

pub fn run_issues_menu(
    session: &mut Session,
    colors: &Colors,
    painter: &Painter,
) -> Option<IssueChoice> {
    let mut menu = IssuesMenu::default();
    let mut actions = ActionsBox::default();
    let mut needs_draw = true;
    let mut placed = PlacedBox::default();
    loop {
        if needs_draw {
            placed = place_issues_box(&menu, session.size(), colors, painter);
            draw_over_backdrop(session, &placed);
            let groups = list_issues_actions();
            draw_actions_box(session, &actions, &groups, session.size(), colors, painter);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_issues_actions();
        if let Some(actions_step) = actions.take_input(&received, &groups, session.size().1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => handle_issues_key(&mut menu, key),
            Input::Resize(..) => IssuesStep::Redraw,
            Input::Click { col, row } => match placed.find_choice(col, row) {
                Some(choice) => {
                    menu.selected = choice;
                    handle_issues_key(&mut menu, KeyEvent::from(KeyCode::Enter))
                }
                None => IssuesStep::Stay,
            },
            Input::Wheel(_) => IssuesStep::Stay,
        };
        match step {
            IssuesStep::Stay => {}
            IssuesStep::Redraw => needs_draw = true,
            IssuesStep::Close => return None,
            IssuesStep::Pick(choice) => return Some(choice),
        }
    }
}
