use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use crossterm::event;

use crate::chats::find_leaf;
use crate::chats::{Chat, load_chats};
use crate::features::intro::{ChatLoad, play_intro};
use crate::features::outro::play_outro;
use crate::features::panel::StatusContext;
use crate::features::picker::{Outcome, load_header_images, run_picker};
use crate::features::settings_panel::setup_rows::SetupEnv;
use crate::features::tab_status::hook::{TabState, build_sequence};
use crate::features::tab_status::name::{find_chat_name, shorten_name};
use crate::features::tab_status::refresh_tab_hooks;
use crate::features::welcome::run_welcome;
use crate::features::whats_new::{
    WhatsNewNeed, build_whats_new_page, decide_whats_new, run_whats_new,
};
use crate::scene::ImageSet;
use crate::settings::{Settings, TabStatus, describe_save_failure};
use crate::setup::apply_skin::{apply_skin_quietly, needs_apply};
use crate::setup::ccl::drop_unwanted_ccl;
use crate::skin::{Skin, SkinIssue, TabMarks, load_skin};
use crate::term::session::{Session, write_to_console};
use crate::term::{Painter, detect_caps, is_pseudo_console};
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

fn find_folders() -> Option<Folders> {
    let claude = choose_claude_dir(read_env("CLAUDE_CONFIG_DIR"), find_home_dir())?;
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

fn start_chat_loading(claude_dir: &Path) -> Receiver<Vec<Chat>> {
    let (sender, receiver) = mpsc::channel();
    let claude_dir = claude_dir.to_path_buf();
    thread::spawn(move || {
        let _ = sender.send(load_chats(&claude_dir, 50));
    });
    receiver
}

fn collect_chats(load: ChatLoad, receiver: &Receiver<Vec<Chat>>) -> Vec<Chat> {
    match load {
        ChatLoad::Loaded(chats) => chats,
        ChatLoad::Pending => receiver.recv().unwrap_or_default(),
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
        Outcome::Resume { dir, id } => {
            let title = chats
                .iter()
                .find(|chat| &chat.id == id)
                .map_or_else(|| dir.clone(), |chat| chat.title.clone());
            Some(("resuming", title))
        }
        Outcome::NewChat { dir } => Some(("new_chat", dir.clone())),
        Outcome::SwitchSkin(_)
        | Outcome::SkinChat
        | Outcome::Update { .. }
        | Outcome::Leave
        | Outcome::Quit => None,
    }
}

fn find_tab_name(outcome: &Outcome, chats: &[Chat]) -> Option<String> {
    let raw = match outcome {
        Outcome::Resume { id, dir } => {
            let transcript = chats
                .iter()
                .find(|chat| &chat.id == id)
                .map(|chat| chat.transcript.as_path());
            find_chat_name(transcript, None, Some(dir))
        }
        Outcome::NewChat { dir } => find_leaf(dir),
        Outcome::SkinChat => "CCL Skin Creation".to_string(),
        Outcome::SwitchSkin(_) | Outcome::Update { .. } | Outcome::Leave | Outcome::Quit => {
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
) -> Vec<Chat> {
    let load = match should_play_intro {
        true => play_intro(session, skin, receiver, name, &folders.cache),
        false => ChatLoad::Pending,
    };
    collect_chats(load, receiver)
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
    chats: &mut [Chat],
    name: &str,
    first_skin: (Skin, Vec<SkinIssue>),
    first_warning: Option<String>,
    updates: &mut UpdateSession,
) -> PickerEnd {
    let (mut skin, mut skin_issues) = first_skin;
    let mut active_skin = skin_name(settings);
    let mut warning = first_warning;
    loop {
        let (images, _image_issues) =
            load_header_images(&skin, session.caps.colors, &folders.cache);
        let status = StatusContext {
            launcher_dir: &folders.launcher,
            active_skin: &active_skin,
            skin_issues: &skin_issues,
        };
        let outcome = run_picker(
            session, chats, &skin, &images, settings, name, &status, updates,
        );
        updates.finish_picker(matches!(outcome, Outcome::SwitchSkin(_)));
        let Outcome::SwitchSkin(chosen) = outcome else {
            return PickerEnd {
                outcome,
                skin,
                images,
                animations: settings.animations,
                warning,
            };
        };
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

fn show_whats_new_once(
    session: &mut Session,
    settings: &mut Settings,
    folders: &Folders,
    skin: &Skin,
) -> Option<String> {
    let current = env!("CARGO_PKG_VERSION");
    let need = decide_whats_new(&settings.last_run_version, settings.welcome_done, current);
    if need == WhatsNewNeed::Skip {
        return None;
    }
    settings.last_run_version = current.to_string();
    let warning = settings
        .save(&folders.launcher)
        .err()
        .map(|error| describe_save_failure(&folders.launcher, &error));
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let page = build_whats_new_page(&need, current, false);
    run_whats_new(session, &page, &skin.colors, &painter);
    warning
}

fn run_session(
    mut session: Session,
    settings: &mut Settings,
    folders: &Folders,
    should_play_intro: bool,
    updates: &mut UpdateSession,
) -> (Outcome, Option<String>, Option<String>) {
    let first_skin = load_skin(&skin_name(settings), &folders.launcher);
    let name = find_display_name();
    let receiver = start_chat_loading(&folders.claude);
    let should_play_intro =
        should_play_intro_for(should_play_intro, &first_skin.0, settings.animations);
    let mut chats = play_intro_when_enabled(
        &mut session,
        &first_skin.0,
        &receiver,
        &name,
        folders,
        should_play_intro,
    );
    let (first_skin, welcome_warning) =
        show_welcome_once(&mut session, settings, folders, &name, first_skin);
    let whats_new_warning = show_whats_new_once(&mut session, settings, folders, &first_skin.0);
    let welcome_warning = welcome_warning.or(whats_new_warning);
    let end = run_picker_until_done(
        &mut session,
        settings,
        folders,
        &mut chats,
        &name,
        first_skin,
        welcome_warning,
        updates,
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

pub fn read_tab_status(launcher_dir: &Path) -> TabStatus {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    Settings::load(launcher_dir, claude_dir).tab_status
}

fn drop_unwanted_ccl_quietly(settings: &Settings, launcher_dir: &Path) {
    let env = SetupEnv::detect(launcher_dir);
    let install_dir = env.find_install_dir();
    let _ = drop_unwanted_ccl(
        settings.ccl_wanted,
        &install_dir,
        &env.search_path,
        env.is_windows,
    );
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
mod tests {
    use super::*;

    fn chat(id: &str, title: &str) -> Chat {
        Chat {
            id: id.to_string(),
            dir: "/x".to_string(),
            leaf: "x".to_string(),
            ts_ms: 0,
            title: title.to_string(),
            branch: None,
            model: None,
            size: 0,
            count: 0,
            prompts: Vec::new(),
            prompts_lower: Vec::new(),
            transcript: std::path::PathBuf::new(),
        }
    }

    #[test]
    fn outro_describes_resume_with_the_chat_title() {
        let outcome = Outcome::Resume {
            dir: "/x".into(),
            id: "b".into(),
        };
        let chats = [chat("a", "first"), chat("b", "second")];
        assert_eq!(
            describe_outro(&outcome, &chats),
            Some(("resuming", "second".to_string()))
        );
    }

    #[test]
    fn tab_name_is_the_chat_name_or_the_folder_leaf() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("b.jsonl");
        std::fs::write(
            &path,
            "{\"type\":\"custom-title\",\"customTitle\":\"second\\nline\"}\n",
        )
        .unwrap();
        let mut renamed = chat("b", "second");
        renamed.transcript = path;
        let resume = Outcome::Resume {
            dir: "/x".into(),
            id: "b".into(),
        };
        assert_eq!(
            find_tab_name(&resume, &[renamed]),
            Some("second".to_string())
        );
        let new_chat = Outcome::NewChat {
            dir: "/work/demo".into(),
        };
        assert_eq!(find_tab_name(&new_chat, &[]), Some("demo".to_string()));
        assert_eq!(find_tab_name(&Outcome::Leave, &[]), None);
    }

    #[test]
    fn untitled_resume_names_the_tab_like_the_first_hook_event() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("b.jsonl");
        let first =
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"first prompt\"}}\n";
        let newest =
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"newest prompt\"}}\n";
        std::fs::write(&path, format!("{first}{newest}")).unwrap();
        let mut untitled = chat("b", "newest prompt");
        untitled.transcript = path.clone();
        let resume = Outcome::Resume {
            dir: "/x".into(),
            id: "b".into(),
        };
        let launcher_name = find_tab_name(&resume, &[untitled]);
        let hook_name = find_chat_name(Some(&path), None, Some("/x"));
        assert_eq!(launcher_name, Some(hook_name));
        assert_eq!(launcher_name, Some("first prompt".to_string()));
    }

    fn announce(
        launcher: &Path,
        claude: &Path,
        tab_status: TabStatus,
        written: &mut Vec<u8>,
    ) -> Option<String> {
        let mut settings = Settings {
            tab_status,
            ..Settings::default()
        };
        let exe = Path::new("/opt/claude-launcher");
        announce_tab_start(
            &mut settings,
            (launcher, claude),
            Some(exe),
            Some("demo".into()),
            |bytes| *written = bytes.to_vec(),
        )
    }

    #[test]
    fn claude_config_dir_wins_over_the_home_folder() {
        let home = Some(PathBuf::from("/h"));
        assert_eq!(
            choose_claude_dir(Some("/c".to_string()), home.clone()),
            Some(PathBuf::from("/c"))
        );
        assert_eq!(
            choose_claude_dir(None, home),
            Some(PathBuf::from("/h").join(".claude"))
        );
        assert_eq!(choose_claude_dir(None, None), None);
    }

    #[test]
    fn tab_start_is_written_only_when_the_hooks_are_in_place() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let mut written = Vec::new();
        let warning = announce(
            launcher.path(),
            claude.path(),
            TabStatus::Launcher,
            &mut written,
        );
        assert_eq!(warning, None);
        assert_eq!(written, b"\x1b]9;4;0;0\x07\x1b]2;demo\x07");

        let mut everywhere_write = Vec::new();
        announce(
            launcher.path(),
            claude.path(),
            TabStatus::Everywhere,
            &mut everywhere_write,
        );
        assert_eq!(everywhere_write, written);

        let root = tempfile::tempdir().unwrap();
        let blocked = root.path().join("file");
        std::fs::write(&blocked, "").unwrap();
        let mut failed_write = Vec::new();
        let warning = announce(
            &blocked,
            claude.path(),
            TabStatus::Launcher,
            &mut failed_write,
        );
        assert!(warning.is_some());
        assert!(failed_write.is_empty());

        let mut disabled_write = Vec::new();
        announce(
            launcher.path(),
            claude.path(),
            TabStatus::Off,
            &mut disabled_write,
        );
        assert!(disabled_write.is_empty());
    }

    #[test]
    fn intro_off_in_skin_skips_intro() {
        let quiet = crate::skin::parse_skin("[intro]\nenabled = false\n", None).0;
        let loud = crate::skin::builtin_skin();
        assert!(should_play_intro_for(true, &loud, true));
        assert!(!should_play_intro_for(true, &quiet, true));
        assert!(!should_play_intro_for(true, &loud, false));
        assert!(!should_play_intro_for(false, &loud, true));
    }

    #[test]
    fn outro_describes_new_chat_and_skips_leave() {
        let new_chat = Outcome::NewChat { dir: "/tmp".into() };
        assert_eq!(
            describe_outro(&new_chat, &[]),
            Some(("new_chat", "/tmp".to_string()))
        );
        assert_eq!(describe_outro(&Outcome::Leave, &[]), None);
    }

    #[test]
    fn chosen_skin_is_saved() {
        let root = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        assert_eq!(save_chosen_skin(&mut settings, "mine", root.path()), None);
        let claude = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(root.path(), claude.path()).skin, "mine");
    }

    #[test]
    fn failed_skin_save_gives_a_warning() {
        let root = tempfile::tempdir().unwrap();
        let blocked = root.path().join("file");
        std::fs::write(&blocked, "").unwrap();
        let mut settings = Settings::default();
        let warning = save_chosen_skin(&mut settings, "mine", &blocked).unwrap();
        assert!(warning.starts_with("claude-launcher: could not save settings to "));
        assert_eq!(settings.skin, "mine");
    }

    #[test]
    fn lost_chat_load_gives_an_empty_list() {
        let (_sender, receiver) = mpsc::channel();
        assert!(collect_chats(ChatLoad::Lost, &receiver).is_empty());
    }

    #[test]
    fn pending_chat_load_waits_for_the_thread() {
        let (sender, receiver) = mpsc::channel();
        sender.send(vec![chat("a", "first")]).unwrap();
        assert_eq!(collect_chats(ChatLoad::Pending, &receiver).len(), 1);
    }
}
