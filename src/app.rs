use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event;

use crate::account::AccountWatch;
use crate::chats::Chat;
use crate::chats::find_leaf;
use crate::chats::index::IndexProgress;
use crate::chats::ready::load_ready_chats;
use crate::chats::trash::empty_old_trash;
use crate::features::account_setup::{ask_to_share_setup_once, protect_other_accounts_once};
use crate::features::better_terminal::{TerminalEnd, suggest_better_terminal};
use crate::features::chat_tabs::account_move::{carry_tabs, has_carried_tabs, take_carried_tabs};
use crate::features::chat_tabs::host::TabHost;
use crate::features::chat_tabs::reopen::{is_restarting, take_saved_chats};
use crate::features::intro::{ChatLoad, play_intro};
use crate::features::keep_chats::{is_question_ahead, show_keep_prompt_once};
use crate::features::loading::wait_for_chats;
use crate::features::manager_intro::{introduce_manager_once, should_introduce};
use crate::features::outro::play_outro;
use crate::features::panel::StatusContext;
use crate::features::picker::{Outcome, load_header_images, run_picker};
use crate::features::star_prompt::show_star_prompt_once;
use crate::features::tab_status::hook::{TabState, build_sequence};
use crate::features::tab_status::name::{find_chat_name, shorten_name};
use crate::features::tab_status::refresh_tab_hooks;
use crate::features::welcome::run_welcome;
use crate::features::whats_new::once::show_whats_new_once;
use crate::log::log_event;
use crate::organize::SavedChat;
use crate::pack::remove_old_backups;
use crate::profiles::shared_setup::refresh_shared_setup;
use crate::profiles::{
    Profiles, find_chosen_dir, find_first_dir, list_launcher_dirs, use_config_dir,
};
use crate::scene::ImageSet;
use crate::settings::{Settings, TabStatus, describe_save_failure};
use crate::setup::apply_skin::{apply_skin_quietly, needs_apply};
use crate::setup::ccl_startup::drop_unwanted_ccl_quietly;
use crate::setup::env::SetupEnv;
use crate::setup::leftovers::remove_leftovers;
use crate::skin::{Skin, SkinIssue, TabMarks, load_skin};
use crate::term::session::{Session, write_to_console};
use crate::term::{Painter, detect_caps, is_pseudo_console};
use crate::undo::trim_old_copies;
use crate::updates::offer::UpdateSession;

struct Folders {
    claude: PathBuf,
    launcher: PathBuf,
    cache: PathBuf,
}

fn read_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

pub fn find_home_dir() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    read_env(variable)
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
        .filter(|home| !home.as_os_str().is_empty())
}

fn choose_claude_dir(config_dir: Option<String>, home: Option<PathBuf>) -> Option<PathBuf> {
    config_dir
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".claude")))
}

pub fn find_main_claude_dir() -> Option<PathBuf> {
    choose_claude_dir(read_env("CLAUDE_CONFIG_DIR"), find_home_dir())
}

pub fn open_last_account() {
    let (Some(first_dir), Some(asked_dir)) = (find_first_dir(), find_main_claude_dir()) else {
        return;
    };
    if asked_dir != first_dir {
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
        refresh_shared_setup(&asked_dir);
        use_config_dir(Some(asked_dir));
        return;
    }
    let last = Profiles::load(&first_dir.join("launcher")).find_last_chosen(&first_dir);
    if last.dir != first_dir && last.dir.is_dir() {
        refresh_shared_setup(&last.dir);
        use_config_dir(Some(last.dir));
    }
}

fn find_folders() -> Option<Folders> {
    let claude = find_chosen_dir().or_else(find_main_claude_dir)?;
    let launcher = claude.join("launcher");
    let cache = launcher.join("cache");
    Some(Folders {
        claude,
        launcher,
        cache,
    })
}

fn find_display_name() -> String {
    let variable = if cfg!(windows) { "USERNAME" } else { "USER" };
    read_env("CLAUDE_LAUNCHER_NAME")
        .or_else(|| read_env(variable))
        .unwrap_or_else(|| "there".to_string())
}

fn build_greeting_name(folders: &Folders) -> String {
    let name = find_display_name();
    let profile = find_main_claude_dir().and_then(|main| {
        let profiles = Profiles::load(&main.join("launcher"));
        (!profiles.others.is_empty()).then(|| profiles.find_name_of(&folders.claude))
    });
    match profile {
        Some(profile) => format!("{name} ({profile})"),
        None => name,
    }
}

#[cfg(unix)]
fn keep_private(launcher_dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::create_dir_all(launcher_dir);
    let _ = std::fs::set_permissions(launcher_dir, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn keep_private(_launcher_dir: &Path) {}

fn start_chat_loading(folders: &Folders, progress: Arc<IndexProgress>) -> Receiver<Vec<Chat>> {
    let (sender, receiver) = mpsc::channel();
    let cache_dir = folders.cache.clone();
    let launcher_dir = folders.launcher.clone();
    thread::spawn(move || {
        keep_private(&launcher_dir);
        let started = Instant::now();
        let chats = load_ready_chats(&launcher_dir, &cache_dir, &progress);
        log_event(
            &launcher_dir,
            &format!(
                "index chats={} read={} ms={}",
                chats.len(),
                progress.total.load(Ordering::Relaxed),
                started.elapsed().as_millis()
            ),
        );
        let _ = sender.send(chats);
        let now_ms = jiff::Timestamp::now().as_millisecond();
        for known in list_launcher_dirs(&launcher_dir) {
            empty_old_trash(&known, now_ms);
            remove_old_backups(&known, now_ms);
            trim_old_copies(&known);
        }
        remove_leftovers(&launcher_dir);
    });
    receiver
}

fn collect_chats(
    load: ChatLoad,
    session: &mut Session,
    skin: &Skin,
    receiver: &Receiver<Vec<Chat>>,
    progress: &IndexProgress,
) -> Vec<Chat> {
    match load {
        ChatLoad::Loaded(chats) => chats,
        ChatLoad::Pending => wait_for_chats(session, skin, receiver, progress),
        ChatLoad::Lost => Vec::new(),
    }
}

fn drain_pending_input() {
    while event::poll(Duration::from_millis(1)).unwrap_or(false) {
        if event::read().is_err() {
            return;
        }
    }
}

fn describe_outro(outcome: &Outcome, chats: &[Chat]) -> Option<(&'static str, String)> {
    match outcome {
        Outcome::Resume { dir, id }
        | Outcome::Fork { dir, id }
        | Outcome::Attach { dir, id, .. } => {
            let title = chats
                .iter()
                .find(|chat| &chat.id == id)
                .map_or_else(|| dir.clone(), |chat| chat.title.clone());
            Some(("resuming", title))
        }
        Outcome::NewChat { dir } | Outcome::Worktree { dir } => Some(("new_chat", dir.clone())),
        Outcome::SwitchSkin(_)
        | Outcome::InProfile { .. }
        | Outcome::SkinChat
        | Outcome::Update { .. }
        | Outcome::Restart
        | Outcome::Leave
        | Outcome::Quit => None,
    }
}

fn find_tab_name(outcome: &Outcome, chats: &[Chat]) -> Option<String> {
    let raw = match outcome {
        Outcome::Resume { id, dir }
        | Outcome::Fork { id, dir }
        | Outcome::Attach { id, dir, .. } => {
            let transcript = chats
                .iter()
                .find(|chat| &chat.id == id)
                .map(|chat| chat.transcript.as_path());
            find_chat_name(transcript, None, Some(dir))
        }
        Outcome::NewChat { dir } | Outcome::Worktree { dir } => find_leaf(dir),
        Outcome::SkinChat => "CCL Skin Creation".to_string(),
        Outcome::SwitchSkin(_)
        | Outcome::InProfile { .. }
        | Outcome::Update { .. }
        | Outcome::Restart
        | Outcome::Leave
        | Outcome::Quit => {
            return None;
        }
    };
    shorten_name(&raw)
}

fn should_play_intro_for(requested: bool, skin: &Skin, animations: bool) -> bool {
    requested && skin.intro.plays(animations)
}

fn play_intro_when_enabled(
    session: &mut Session,
    skin: &Skin,
    receiver: &Receiver<Vec<Chat>>,
    name: &str,
    folders: &Folders,
    should_play_intro: bool,
    progress: &IndexProgress,
) -> Vec<Chat> {
    let load = match should_play_intro {
        true => play_intro(session, skin, receiver, name, &folders.cache, progress),
        false => ChatLoad::Pending,
    };
    collect_chats(load, session, skin, receiver, progress)
}

struct PickerEnd {
    outcome: Outcome,
    skin: Skin,
    images: ImageSet,
    animations: bool,
    warning: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn run_picker_until_done(
    session: &mut Session,
    settings: &mut Settings,
    folders: &Folders,
    chats: &mut Vec<Chat>,
    name: &str,
    first_skin: (Skin, Vec<SkinIssue>),
    first_warning: Option<String>,
    updates: &mut UpdateSession,
    account: &mut AccountWatch,
    mut saved: Vec<SavedChat>,
) -> PickerEnd {
    let mut kept_tabs = take_carried_tabs(&folders.launcher);
    let (mut skin, mut skin_issues) = first_skin;
    let mut active_skin = skin_name(settings);
    let mut warning = first_warning;
    loop {
        session.show_skin(&skin);
        let painter = Painter::new(session.caps.colors, session.caps.unicode);
        let tabs = kept_tabs.get_or_insert_with(|| {
            let mut host = TabHost::new(&folders.launcher, &skin, painter);
            host.saved = std::mem::take(&mut saved);
            host
        });
        tabs.show_skin(&skin, painter);
        let (images, _image_issues) =
            load_header_images(&skin, session.caps.colors, &folders.cache);
        let status = StatusContext {
            launcher_dir: &folders.launcher,
            active_skin: &active_skin,
            skin_issues: &skin_issues,
        };
        let outcome = run_picker(
            session, chats, &skin, &images, settings, name, &status, updates, account, tabs,
        );
        updates.finish_picker(matches!(outcome, Outcome::SwitchSkin(_)));
        let is_changing_account = matches!(outcome, Outcome::InProfile { .. });
        if let Some(host) = kept_tabs.take_if(|_| is_changing_account) {
            carry_tabs(host);
        }
        let Outcome::SwitchSkin(chosen) = outcome else {
            return PickerEnd {
                outcome,
                skin,
                images,
                animations: settings.animations,
                warning,
            };
        };
        log_event(&folders.launcher, &format!("skin_switch {chosen}"));
        let saved = save_chosen_skin(settings, &chosen, &folders.launcher);
        warning = warning
            .or(saved)
            .or_else(|| apply_skin_quietly(&folders.launcher));
        (skin, skin_issues) = load_skin(&chosen, &folders.launcher);
        active_skin = chosen;
    }
}

fn show_welcome_once(
    session: &mut Session,
    settings: &mut Settings,
    folders: &Folders,
    name: &str,
    first_skin: (Skin, Vec<SkinIssue>),
) -> ((Skin, Vec<SkinIssue>), Option<String>) {
    if settings.welcome_done {
        return (first_skin, None);
    }
    let warning = run_welcome(session, settings, &folders.launcher, name, &first_skin.0);
    (load_skin(&skin_name(settings), &folders.launcher), warning)
}

fn show_news_once(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
) -> Option<String> {
    let whats_new_warning = show_whats_new_once(session, settings, launcher_dir, skin);
    let is_introducing = should_introduce(settings, session.size());
    let intro_warning = introduce_manager_once(session, settings, launcher_dir, skin);
    let star_warning = match is_introducing {
        true => None,
        false => show_star_prompt_once(session, settings, launcher_dir, skin),
    };
    whats_new_warning.or(intro_warning).or(star_warning)
}

fn start_account(settings: &Settings, folders: &Folders) -> AccountWatch {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    AccountWatch::start(&folders.launcher, &search_path, settings.usage_limits)
}

fn run_session(
    mut session: Session,
    settings: &mut Settings,
    folders: &Folders,
    should_play_intro: bool,
    updates: &mut UpdateSession,
) -> (Outcome, Option<String>, Option<String>) {
    let saved_chats = take_saved_chats(&folders.launcher);
    let first_skin = load_skin(&skin_name(settings), &folders.launcher);
    session.show_skin(&first_skin.0);
    let terminal_end = match should_play_intro {
        true => suggest_better_terminal(&mut session, settings, &folders.launcher, &first_skin.0),
        false => TerminalEnd::Stayed(None),
    };
    let TerminalEnd::Stayed(terminal_warning) = terminal_end else {
        return (Outcome::Leave, None, None);
    };
    let name = build_greeting_name(folders);
    let progress = Arc::new(IndexProgress::default());
    let receiver = start_chat_loading(folders, Arc::clone(&progress));
    let early_account =
        (!is_question_ahead(settings, &folders.launcher)).then(|| start_account(settings, folders));
    let should_play_intro =
        should_play_intro_for(should_play_intro, &first_skin.0, settings.animations);
    let mut chats = play_intro_when_enabled(
        &mut session,
        &first_skin.0,
        &receiver,
        &name,
        folders,
        should_play_intro,
        &progress,
    );
    let (first_skin, welcome_warning) =
        show_welcome_once(&mut session, settings, folders, &name, first_skin);
    let keep_warning = show_keep_prompt_once(
        &mut session,
        settings,
        &folders.launcher,
        &first_skin.0,
        &mut chats,
    );
    let news_warning = match has_carried_tabs() {
        true => None,
        false => show_news_once(&mut session, settings, &folders.launcher, &first_skin.0),
    };
    let painter =
        Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&first_skin.0.glyphs);
    let look = (&first_skin.0.colors, &painter);
    let others_warning = protect_other_accounts_once(&mut session, look, &folders.launcher);
    let share_warning = ask_to_share_setup_once(&mut session, look, &folders.launcher);
    let welcome_warning = terminal_warning
        .or(welcome_warning)
        .or(keep_warning)
        .or(news_warning)
        .or(others_warning)
        .or(share_warning);
    let mut account = early_account.unwrap_or_else(|| start_account(settings, folders));
    let end = run_picker_until_done(
        &mut session,
        settings,
        folders,
        &mut chats,
        &name,
        first_skin,
        welcome_warning,
        updates,
        &mut account,
        saved_chats,
    );
    let outro =
        describe_outro(&end.outcome, &chats).filter(|_| end.skin.outro.plays(end.animations));
    if let Some((key, title)) = outro {
        let label = end.skin.outro.find_text(key);
        play_outro(&mut session, label, &title, &end.skin, &end.images);
    }
    drain_pending_input();
    let tab_name = find_tab_name(&end.outcome, &chats);
    (end.outcome, end.warning, tab_name)
}

fn save_chosen_skin(settings: &mut Settings, skin: &str, launcher_dir: &Path) -> Option<String> {
    settings.skin = skin.to_string();
    let error = settings.save(launcher_dir).err()?;
    Some(describe_save_failure(launcher_dir, &error))
}

fn skin_name(settings: &Settings) -> String {
    read_env("CLAUDE_LAUNCHER_SKIN").unwrap_or_else(|| settings.skin.clone())
}

pub fn is_restarted() -> bool {
    find_launcher_dir().is_some_and(|dir| is_restarting(&dir))
}

pub fn find_launcher_dir() -> Option<PathBuf> {
    find_folders().map(|folders| folders.launcher)
}

pub fn read_active_skin_name(launcher_dir: &Path) -> String {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    skin_name(&Settings::load(launcher_dir, claude_dir))
}

fn announce_tab_start(
    settings: &mut Settings,
    folders: (&Path, &Path),
    hook_exe: Option<&Path>,
    tab_name: Option<String>,
    write: impl FnOnce(&[u8]),
) -> Option<String> {
    let (launcher_dir, claude_dir) = folders;
    let warning = refresh_tab_hooks(settings, launcher_dir, claude_dir, hook_exe);
    let is_active = settings.tab_status != TabStatus::Off && warning.is_none();
    if let Some(name) = tab_name.filter(|_| is_active) {
        write(build_sequence(&TabState::Quiet, &name, &TabMarks::default()).as_bytes());
    }
    warning
}

pub fn uses_new_view(launcher_dir: &Path) -> bool {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    Settings::load(launcher_dir, claude_dir).new_view
}

pub fn read_tab_status(launcher_dir: &Path) -> TabStatus {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    Settings::load(launcher_dir, claude_dir).tab_status
}

pub fn run(should_play_intro: bool, updates: &mut UpdateSession) -> Outcome {
    let caps = detect_caps(
        &|name| std::env::var(name).ok(),
        cfg!(windows),
        is_pseudo_console(),
    );
    let Some(folders) = find_folders() else {
        eprintln!("claude-launcher: could not find your home folder");
        return Outcome::Leave;
    };
    let (mut settings, migration_warning) =
        Settings::load_with_warning(&folders.launcher, &folders.claude);
    log_event(
        &folders.launcher,
        &format!(
            "start version={} os={} terminal={} skin={}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            caps.terminal,
            skin_name(&settings)
        ),
    );
    drop_unwanted_ccl_quietly(&settings, &folders.launcher);
    let apply_warning = needs_apply(&folders.launcher)
        .then(|| apply_skin_quietly(&folders.launcher))
        .flatten();
    let (outcome, save_warning, tab_name) = match Session::open(caps) {
        Ok(session) => run_session(session, &mut settings, &folders, should_play_intro, updates),
        Err(error) => {
            eprintln!("claude-launcher: no terminal available ({error})");
            (Outcome::Leave, None, None)
        }
    };
    let hooks_warning = announce_tab_start(
        &mut settings,
        (&folders.launcher, &folders.claude),
        SetupEnv::detect(&folders.launcher)
            .find_hook_exe()
            .as_deref(),
        tab_name,
        write_to_console,
    );
    let warnings = migration_warning
        .into_iter()
        .chain(apply_warning)
        .chain(save_warning)
        .chain(hooks_warning);
    for warning in warnings {
        eprintln!("{warning}");
    }
    outcome
}

#[cfg(test)]
mod tests;
