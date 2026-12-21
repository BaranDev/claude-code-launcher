use std::path::Path;
use std::time::Duration;

use crate::features::actions::actions_box::draw_actions_box;
use crate::features::actions::{ActionsBox, ActionsStep};
use crate::features::panel::{PlacedBox, draw_over_backdrop};
use crate::features::update_prompt::list_update_prompt_actions;
use crate::features::update_prompt::{
    PromptChoice, PromptState, PromptStep, build_changelog_page, find_prompt_rect,
    handle_prompt_click, handle_prompt_key, is_prompt_too_small, render_fetching_prompt,
    render_update_prompt, save_skipped_version,
};
use crate::features::whats_new::{WhatsNewExit, run_whats_new};
use crate::settings::Settings;
use crate::setup::update::InstallKind;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::ui::Rect;
use crate::updates::changelog::fetch_changelog;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptExit {
    Closed(Option<String>),
    Update,
}

pub struct PromptScene<'a> {
    pub backdrop: &'a [String],
    pub colors: &'a Colors,
    pub painter: &'a Painter,
}

fn read_changelog_choice(
    session: &mut Session,
    state: &PromptState,
    kind: InstallKind,
    area: Rect,
    scene: &PromptScene,
) -> WhatsNewExit {
    let fetching = PlacedBox {
        rows: render_fetching_prompt(state, kind, scene.colors, scene.painter),
        left: area.x,
        top: area.y,
        start: 0,
    };
    draw_over_backdrop(session, scene.backdrop, &fetching);
    let page = build_changelog_page(
        &state.latest,
        env!("CARGO_PKG_VERSION"),
        state.can_update,
        fetch_changelog,
    );
    run_whats_new(session, &page, scene.colors, scene.painter)
}

pub fn run_update_prompt(
    session: &mut Session,
    scene: &PromptScene,
    mut state: PromptState,
    kind: InstallKind,
    settings: &mut Settings,
    launcher_dir: &Path,
) -> PromptExit {
    let size = session.size();
    let height = render_update_prompt(&state, kind, scene.colors, scene.painter).len();
    if is_prompt_too_small(height, size) {
        return PromptExit::Closed(None);
    }
    let area = find_prompt_rect(height, size);
    let mut needs_draw = true;
    let mut actions = ActionsBox::default();
    loop {
        if session.size() != size {
            return PromptExit::Closed(None);
        }
        if needs_draw {
            let placed = PlacedBox {
                rows: render_update_prompt(&state, kind, scene.colors, scene.painter),
                left: area.x,
                top: area.y,
                start: 0,
            };
            draw_over_backdrop(session, scene.backdrop, &placed);
            let groups = list_update_prompt_actions(&state);
            draw_actions_box(
                session,
                &actions,
                &groups,
                size,
                scene.colors,
                scene.painter,
            );
            needs_draw = false;
        }
        let Some(received) = poll_input(Duration::from_millis(500)) else {
            continue;
        };
        let groups = list_update_prompt_actions(&state);
        if let Some(actions_step) = actions.take_input(&received, &groups, size.1) {
            needs_draw |= actions_step == ActionsStep::Redraw;
            continue;
        }
        let step = match received {
            Input::Key(key) => handle_prompt_key(&mut state, key.code),
            Input::Click { col, row } => handle_prompt_click(&state, col, row, area),
            Input::Wheel(_) => PromptStep::Stay,
            Input::Resize(..) => return PromptExit::Closed(None),
        };
        match step {
            PromptStep::Stay => {}
            PromptStep::Redraw => needs_draw = true,
            PromptStep::Choose(PromptChoice::Update) => return PromptExit::Update,
            PromptStep::Choose(PromptChoice::Later) => return PromptExit::Closed(None),
            PromptStep::Choose(PromptChoice::Skip) => {
                let message = save_skipped_version(settings, &state.latest, launcher_dir);
                return PromptExit::Closed(message);
            }
            PromptStep::Choose(PromptChoice::ReadChangelog) => {
                if read_changelog_choice(session, &state, kind, area, scene) == WhatsNewExit::Update
                {
                    return PromptExit::Update;
                }
                needs_draw = true;
            }
        }
    }
}
