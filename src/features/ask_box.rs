use std::time::Duration;

use crossterm::event::KeyEvent;

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{ActionGroup, ActionsBox, ActionsStep};
use crate::features::panel::PlacedBox;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;

pub fn ask_in_box<Answer>(
    session: &mut Session,
    colors: &Colors,
    painter: &Painter,
    groups: &[ActionGroup],
    place: &dyn Fn((usize, usize)) -> PlacedBox,
    handle_key: fn(KeyEvent) -> Option<Answer>,
) -> Answer {
    let mut needs_draw = true;
    let mut actions = ActionsBox::default();
    loop {
        if needs_draw {
            let placed = place(session.size());
            session.clear();
            session.draw_block(&placed.rows, placed.left, placed.top);
            draw_actions_box(session, &actions, groups, session.size(), colors, painter);
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        if let Some(step) = actions.take_input(&received, groups, session.size().1) {
            needs_draw |= step == ActionsStep::Redraw;
            continue;
        }
        let answer = match received {
            Input::Key(key) => handle_key(key),
            Input::Resize(..) => {
                needs_draw = true;
                None
            }
            Input::Wheel(_) | Input::Click { .. } => None,
        };
        if let Some(answer) = answer {
            return answer;
        }
    }
}
