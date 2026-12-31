use std::path::Path;
use std::time::{Duration, Instant};

use super::organize_keys::load_organization;
use super::panels::{self, PanelsEnd, switch_to_old_view};
use super::{Action, Outcome, Picker, header_lines_with_limits, render_picker};
use crate::account::{AccountNews, AccountWatch};
use crate::chats::Chat;
use crate::chats::index::{IndexProgress, load_deleted_chats};
use crate::chats::ready::load_ready_chats;
use crate::chats::retention::{count_expiring_chats, mark_expiring_chats, read_keep_limit};
use crate::features::chat_tabs::host::TabHost;
use crate::features::chat_wrap::look::{EDGE_REPEAT, is_due};
use crate::features::claude_update::{ClaudeUpdateEnd, ask_for_claude_update};
use crate::features::intro::pick_spinner_frame;
use crate::features::login_notice::offer_sign_in;
use crate::features::panel::{StatusContext, draw_over_backdrop};
use crate::features::popups::{Popup, PopupChange, PopupKind};
use crate::features::tools::choose_profile;
use crate::features::tools::list_screen::Stage;
use crate::features::update_prompt::PromptState;
use crate::features::update_prompt::run::{PromptExit, PromptScene, run_update_prompt};
use crate::scene::ImageSet;
use crate::settings::Settings;
use crate::skin::{Skin, SkinIssue};
use crate::term::input::{Input, poll_input};

use super::deleted_view::run_deleted_view;
use super::footer::is_footer_sliding;
use super::home_tabs::{TabsStep, run_set_action, settle_outcome, take_tab_input, visit};
use super::home_tools::{
    answer_account_switch, ask_new_folder, open_home_tool, open_tools, settle_tools_end,
};
use super::intro_replay::replay_intro;
use super::limits_line::LimitsView;
use super::render::is_list_sliding;
use super::row_state::list_notes_by_chat;
use super::saved_tabs::load_tab_sets;
use super::update_steps::{InstallStep, follow_install, start_update};
use crate::term::session::Session;
use crate::term::{ColorMode, Painter};
use crate::ui::Rect;
use crate::updates::offer::UpdateSession;

pub(super) fn draw_picker_actions(
    session: &mut Session,
    picker: &Picker,
    has_chats: bool,
    size: (usize, usize),
    skin: &Skin,
    painter: &Painter,
) {
    let Some(placed) = picker.place_actions(has_chats, size, &skin.colors, painter) else {
        return;
    };
    draw_over_backdrop(session, &placed);
}

pub(super) fn queue_area(session: &mut Session, rows: &[String], area: Rect) {
    session.queue_rows(
        rows.get(area.y..area.y + area.h).unwrap_or_default(),
        area.y,
    );
}

fn describe_expiring(chats: &[Chat]) -> Option<String> {
    match count_expiring_chats(chats) {
        0 => None,
        1 => Some("1 chat gets auto-deleted this week. Ctrl+O keeps it longer.".to_string()),
        count => Some(format!(
            "{count} chats get auto-deleted this week. Ctrl+O keeps them longer."
        )),
    }
}

pub(super) fn refresh_expiring(chats: &mut [Chat], launcher_dir: &Path) {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let keep_days = read_keep_limit(claude_dir).days;
    mark_expiring_chats(chats, keep_days, jiff::Timestamp::now().as_millisecond());
}

pub(super) fn reload_chats(chats: &mut Vec<Chat>, launcher_dir: &Path) {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let cache_dir = launcher_dir.join("cache");
    *chats = load_ready_chats(
        claude_dir,
        launcher_dir,
        &cache_dir,
        &IndexProgress::default(),
    );
}

pub fn load_header_images(
    skin: &Skin,
    mode: ColorMode,
    cache_dir: &Path,
) -> (ImageSet, Vec<SkinIssue>) {
    ImageSet::load_for_header(skin, mode, 34, 8, cache_dir)
}

fn view_limits(
    account: &AccountWatch,
    skin: &Skin,
    painter: &Painter,
    settings: &Settings,
    waiting: Option<String>,
) -> LimitsView {
    let frame = match settings.animations {
        true => account.started.elapsed().as_millis() as usize / 150,
        false => 0,
    };
    LimitsView {
        limits: account.limits,
        spinner: account
            .is_reading_limits()
            .then(|| pick_spinner_frame(skin, painter.is_unicode(), frame)),
        waiting,
        is_manager: settings.new_view,
        chats_bytes: 0,
    }
}

fn find_header_margin(limits: &LimitsView, screen_width: usize) -> usize {
    match (limits.is_manager, screen_width >= 80) {
        (true, true) => 6,
        (true, false) => 2,
        (false, _) => 4,
    }
}

fn settle_outdated_claude(
    session: &mut Session,
    picker: &mut Picker,
    (skin, painter): (&Skin, &Painter),
    version: &str,
    updates: &mut UpdateSession,
) -> ClaudeUpdateEnd {
    let end = match updates.is_old_claude_kept {
        true => ClaudeUpdateEnd::KeptOld,
        false => ask_for_claude_update(session, skin, painter, version),
    };
    updates.is_old_claude_kept = end == ClaudeUpdateEnd::KeptOld;
    match &end {
        ClaudeUpdateEnd::Updated(version) => {
            picker.show_notice(&format!("Claude is now {version}."));
        }
        ClaudeUpdateEnd::KeptOld => picker.show_warning(format!(
            "Your Claude {version} is outdated. Please update it in a new terminal."
        )),
        ClaudeUpdateEnd::Leave => {}
    }
    end
}

#[allow(clippy::too_many_arguments)]
pub fn run_picker(
    session: &mut Session,
    chats: &mut Vec<Chat>,
    skin: &Skin,
    images: &ImageSet,
    settings: &mut Settings,
    name: &str,
    status: &StatusContext,
    updates: &mut UpdateSession,
    account: &mut AccountWatch,
    tabs: &mut TabHost,
) -> Outcome {
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let home = std::env::home_dir().unwrap_or_default();
    let now = jiff::Zoned::now();
    let mut picker = Picker::new();
    picker.has_animations = settings.animations;
    picker.page_size = settings.page_size;
    status.launcher_dir.clone_into(&mut picker.launcher_dir);
    picker.organization = load_organization(status.launcher_dir, chats);
    picker.tab_sets = load_tab_sets(status.launcher_dir, chats);
    home.clone_into(&mut picker.home);
    picker.open(chats);
    if let Some(failure) = updates.failure.clone() {
        picker.show_error(failure);
    }
    if let Some(notice) = describe_expiring(chats) {
        picker.show_warning(notice);
    }
    let mut size = (0, 0);
    let mut header = Vec::new();
    let mut needs_header = true;
    let mut needs_draw = true;
    let mut is_notice_sliding = false;
    let build_header = |chats: &[Chat], limits: &LimitsView, screen_width: usize| {
        header_lines_with_limits(
            chats,
            skin,
            images,
            &painter,
            screen_width.saturating_sub(find_header_margin(limits, screen_width)),
            name,
            now.hour() as u8,
            now.date(),
            limits,
        )
    };
    let mut last_key = Instant::now();
    picker.has_tools = settings.new_view;
    picker.is_manager = settings.new_view;
    tabs.follow_settings(settings, &session.caps, skin);
    picker.follow_tabs(tabs.is_on, chats);
    tabs.reopen_saved_chats(chats);
    if let Some(notice) = tabs.notice.take() {
        picker.show_error(notice);
    }
    let mut leaving = tabs.next_start.take();
    if std::mem::take(&mut tabs.is_leaving_chats) && !tabs.tabs.is_empty() {
        let step = visit(session, &mut picker, chats, status.launcher_dir, tabs);
        if let TabsStep::Leave(outcome) = step {
            return outcome;
        }
    }
    tabs.look_up_sessions();
    let mut sessions_at = Instant::now() + EDGE_REPEAT;
    let (mut measured_chats, mut shown_bytes) = (usize::MAX, 0);
    loop {
        if let Some(outcome) = leaving.take() {
            let mut stage = Stage {
                session,
                colors: &skin.colors,
                painter: &painter,
                path: String::new(),
            };
            let outcome = choose_profile(
                &mut stage,
                chats,
                status.launcher_dir,
                &account.limits,
                outcome,
            );
            let step = settle_outcome(
                session,
                &mut picker,
                chats,
                status.launcher_dir,
                tabs,
                outcome,
            );
            if let TabsStep::Leave(outcome) = step {
                return outcome;
            }
            size = (0, 0);
            continue;
        }
        if let Some(answer) = tabs.account_switch.take_answer() {
            leaving = answer_account_switch(session, tabs, (&skin.colors, &painter), answer);
            let should_go_back = leaving.is_none() && tabs.is_leaving_chats;
            if should_go_back
                && let TabsStep::Leave(outcome) =
                    visit(session, &mut picker, chats, status.launcher_dir, tabs)
            {
                return outcome;
            }
            size = (0, 0);
            continue;
        }
        tabs.follow_account_switch();
        if tabs.bring_stopped_chat() {
            size = (0, 0);
        }
        tabs.draw_home_bar(session, last_key.elapsed() > Duration::from_secs(120));
        if is_due(&mut sessions_at, EDGE_REPEAT) {
            tabs.refresh_sessions();
        }
        tabs.follow_sessions();
        let live_notes = list_notes_by_chat(tabs.list_live_notes(), chats);
        if live_notes != picker.live_notes {
            picker.live_notes = live_notes;
            needs_header = true;
        }
        if chats.len() != measured_chats {
            measured_chats = chats.len();
            picker.measure_chats();
        }
        if picker.total_size.read() != shown_bytes {
            shown_bytes = picker.total_size.read();
            needs_header = true;
        }
        let current_size = session.size();
        if current_size != size {
            size = current_size;
            session.clear();
            needs_header = true;
        }
        if needs_header {
            let waiting = tabs.find_waiting_name();
            let limits = LimitsView {
                chats_bytes: shown_bytes,
                ..view_limits(account, skin, &painter, settings, waiting)
            };
            header = build_header(chats, &limits, size.0);
            needs_header = false;
            needs_draw = true;
        }
        if let Some(popup) = picker.take_popup() {
            tabs.popups.show(popup);
        }
        let popup_change = tabs
            .popups
            .update_on_home(size, settings, (&skin.colors, &painter));
        needs_draw |= popup_change == PopupChange::Places;
        let has_chats = !chats.is_empty();
        let layout = picker.find_layout(size, has_chats);
        if needs_draw {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.queue_rows(&rows, 0);
            session.backdrop = rows;
            draw_picker_actions(session, &picker, has_chats, size, skin, &painter);
            is_notice_sliding = is_list_sliding(&picker, chats, skin, &layout, &painter);
        }
        if needs_draw || popup_change == PopupChange::Cards {
            tabs.popups.draw_over(session);
        }
        needs_draw = false;
        session.keep_edge_color();
        let news = account.poll();
        if let Some(warning) = account.take_login_warning() {
            tabs.popups.show(Popup::new(PopupKind::Attention, &warning));
        }
        match news {
            Some(AccountNews::Limits(_) | AccountNews::Unchanged) => {
                tabs.account_switch.check_soon(false);
                needs_header = true;
                continue;
            }
            Some(AccountNews::Outdated(version)) => {
                let look = (skin, &painter);
                let end = settle_outdated_claude(session, &mut picker, look, &version, updates);
                if matches!(end, ClaudeUpdateEnd::Updated(_)) {
                    let search_path = std::env::var_os("PATH").unwrap_or_default();
                    *account = AccountWatch::start(
                        status.launcher_dir,
                        &search_path,
                        settings.usage_limits,
                    );
                }
                leaving = (end == ClaudeUpdateEnd::Leave).then_some(Outcome::Leave);
                size = (0, 0);
                continue;
            }
            Some(AccountNews::LoggedOut) => {
                let look = (&skin.colors, &painter);
                match offer_sign_in(session, look, status.launcher_dir) {
                    Ok(()) => {
                        let search_path = std::env::var_os("PATH").unwrap_or_default();
                        *account = AccountWatch::start(
                            status.launcher_dir,
                            &search_path,
                            settings.usage_limits,
                        );
                    }
                    Err(problem) => picker.show_lasting_error(problem),
                }
                size = (0, 0);
                continue;
            }
            None => {}
        }
        let mut stage = Stage {
            session,
            colors: &skin.colors,
            painter: &painter,
            path: String::new(),
        };
        let is_idle = last_key.elapsed() > Duration::from_secs(2);
        match follow_install(&mut stage, &mut picker, tabs, updates, is_idle) {
            InstallStep::Nothing => {}
            step => {
                leaving = (step == InstallStep::Restart).then_some(Outcome::Restart);
                size = (0, 0);
                continue;
            }
        }
        updates.poll();
        let offer = updates.take_offer(
            &settings.skip_version,
            updates.has_seen_keys,
            updates.is_first_picker,
        );
        if let Some(latest) = offer {
            let scene = PromptScene {
                colors: &skin.colors,
                painter: &painter,
            };
            let state = PromptState::new(latest.clone(), updates.kind);
            let exit = run_update_prompt(
                session,
                &scene,
                state,
                updates.kind,
                settings,
                status.launcher_dir,
            );
            session.clear();
            needs_draw = true;
            match exit {
                PromptExit::Update => leaving = start_update(&mut picker, updates, latest),
                PromptExit::Closed(None) => {}
                PromptExit::Closed(Some(message)) => picker.show_error(message),
            }
            continue;
        }
        let hints_row = layout.find_hints_row();
        let is_sliding = is_notice_sliding
            || !picker.is_manager
                && is_footer_sliding(&picker, has_chats, &skin.colors, &painter, hints_row.w);
        let is_loading = account.is_reading_limits() && settings.animations;
        let wait = Duration::from_millis(match is_sliding || is_loading {
            true => 150,
            false => 500,
        });
        let input = poll_input(tabs.popups.find_wait(wait));
        if input.is_none() && is_sliding && !picker.is_actions_open() {
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            queue_area(session, &rows, hints_row);
            if is_notice_sliding {
                queue_area(session, &rows, layout.list_area());
            }
            tabs.popups.draw_over(session);
        }
        if input.is_none() && is_loading && !picker.is_actions_open() {
            let limits = view_limits(account, skin, &painter, settings, tabs.find_waiting_name());
            header = build_header(chats, &limits, size.0);
            let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
            session.queue_rows(rows.get(6..=7).unwrap_or_default(), 6);
            tabs.popups.draw_over(session);
        }
        let Some(input) = input else {
            continue;
        };
        last_key = Instant::now();
        if matches!(input, Input::Key(_)) {
            updates.note_key_pressed();
        }
        match take_tab_input(
            session,
            &mut picker,
            chats,
            status.launcher_dir,
            tabs,
            &input,
        ) {
            TabsStep::NotMine => {}
            TabsStep::Redraw => {
                needs_draw = true;
                continue;
            }
            TabsStep::Restart => {
                last_key = Instant::now();
                updates.install.offer_again_when_blocked();
                updates.check_again(status.launcher_dir, settings);
                size = (0, 0);
                continue;
            }
            TabsStep::Leave(outcome) => return outcome,
        }
        let action = picker.handle(input, chats, &layout, &home);
        picker.apply_saved_title(chats);
        if picker.apply_removed_chat(chats) {
            size = (0, 0);
        }
        panels::save_animations_change(&mut picker, settings, status.launcher_dir);
        match action {
            Action::Done(outcome) => leaving = Some(outcome),
            Action::Redraw => needs_draw = true,
            Action::OpenDeleted => {
                needs_draw = true;
                picker.message = None;
                let claude_dir = status.launcher_dir.parent().unwrap_or(status.launcher_dir);
                let cache_dir = status.launcher_dir.join("cache");
                let mut deleted = load_deleted_chats(claude_dir, &cache_dir, status.launcher_dir);
                if deleted.is_empty() {
                    picker.show_notice("No deleted chats.");
                    continue;
                }
                let known_limits = LimitsView {
                    limits: account.limits,
                    spinner: None,
                    waiting: None,
                    is_manager: settings.new_view,
                    chats_bytes: shown_bytes,
                };
                let end = run_deleted_view(
                    session,
                    &mut deleted,
                    skin,
                    &|width| build_header(chats, &known_limits, width),
                    status.launcher_dir,
                    &painter,
                    (&mut tabs.popups, settings),
                );
                if let Some(outcome) = end.outcome {
                    leaving = Some(outcome);
                    continue;
                }
                if end.has_restored {
                    reload_chats(chats, status.launcher_dir);
                    picker.refresh_hits(chats);
                }
                size = (0, 0);
            }
            action @ (Action::OpenTools | Action::SearchInside(_)) => {
                size = (0, 0);
                let words = match action {
                    Action::SearchInside(words) => Some(words),
                    _ => None,
                };
                leaving = open_tools(
                    session,
                    &mut picker,
                    chats,
                    status.launcher_dir,
                    tabs,
                    (&skin.colors, &painter),
                    words,
                );
            }
            action @ (Action::SaveTabs | Action::OpenTabSet(_)) => {
                size = (0, 0);
                let launcher_dir = status.launcher_dir;
                let step = run_set_action(session, &mut picker, chats, launcher_dir, tabs, &action);
                if let TabsStep::Leave(outcome) = step {
                    return outcome;
                }
            }
            Action::AskNewFolder(index) => {
                size = (0, 0);
                let look = (&skin.colors, &painter);
                leaving = chats
                    .get(index)
                    .and_then(|chat| ask_new_folder(session, &picker, chat, look));
            }
            Action::ReplayIntro => {
                replay_intro(session, skin, name, status.launcher_dir, chats);
                session.clear();
                needs_draw = true;
            }
            Action::OpenStatus | Action::OpenSettings => {
                let Some(first) = panels::Panel::from_action(&action) else {
                    continue;
                };
                let opening = (first, tabs.count_open());
                tabs.popups.clear();
                let selected = picker
                    .find_selected_chat()
                    .filter(|_| !picker.is_folder_view);
                let place = (status.launcher_dir, &*tabs);
                let look = (&skin.colors, &painter);
                let end = panels::run_panels(
                    session,
                    skin,
                    status,
                    settings,
                    updates,
                    opening,
                    &mut |session, tool| {
                        open_home_tool(session, chats, selected, place, look, tool)
                    },
                );
                tabs.account_switch.check_soon(false);
                if end == PanelsEnd::LeaveNewView {
                    switch_to_old_view(session, &mut picker, settings, status.launcher_dir, tabs);
                }
                picker.has_tools = settings.new_view;
                picker.is_manager = settings.new_view;
                picker.has_animations = settings.animations;
                refresh_expiring(chats, status.launcher_dir);
                let search_path = std::env::var_os("PATH").unwrap_or_default();
                account.follow_setting(status.launcher_dir, &search_path, settings.usage_limits);
                tabs.follow_settings(settings, &session.caps, skin);
                picker.follow_tabs(tabs.is_on, chats);
                session.clear();
                size = (0, 0);
                leaving = match end {
                    PanelsEnd::Leave(outcome) => Some(outcome),
                    PanelsEnd::Tool(end) => {
                        settle_tools_end(&mut picker, chats, status.launcher_dir, end)
                    }
                    PanelsEnd::Closed | PanelsEnd::LeaveNewView => None,
                };
            }
            Action::None => {}
        }
    }
}
