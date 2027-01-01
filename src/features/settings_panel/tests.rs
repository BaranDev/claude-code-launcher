use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::setup_rows::{SetupModel, SetupRow};
use super::skin_editor_rows::NewSkinFlow;
use super::*;
use crate::chats::retention::read_keep_limit;
use crate::features::panel::StatusContext;
use crate::features::skin_editor::start::StartingPoint;
use crate::setup::env::SetupEnv;
use crate::skin::{SkinEntry, SkinIssue, builtin_skin};
use crate::term::{ColorMode, Painter};

const SKIN_CHAT_LABEL: &str = "Have Claude make a skin for you";

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(letter: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)
}

fn visible_text(line: &str) -> String {
    let mut text = String::new();
    let mut in_escape = false;
    for glyph in line.chars() {
        match (in_escape, glyph) {
            (true, 'm') => in_escape = false,
            (true, _) => {}
            (false, '\x1b') => in_escape = true,
            (false, _) => text.push(glyph),
        }
    }
    text
}

fn entry(name: &str) -> SkinEntry {
    SkinEntry {
        name: name.to_string(),
        author: "someone".to_string(),
        builtin: name == "synthwave",
        issues: Vec::new(),
    }
}

fn skins() -> Vec<SkinEntry> {
    vec![entry("synthwave"), entry("mine")]
}

fn test_env(root: &Path, launcher_dir: &Path) -> SetupEnv {
    let exe = root.join("claude-launcher");
    std::fs::write(&exe, "binary").unwrap();
    SetupEnv {
        is_windows: false,
        home: root.join("home"),
        local_app_data: None,
        search_path: std::ffi::OsString::new(),
        launcher_dir: launcher_dir.to_path_buf(),
        claude_dir: root.join("home").join(".claude"),
        current_exe: Some(exe),
        add_to_path: Box::new(|_| Ok(())),
    }
}

fn quiet_model(settings: &Settings) -> SetupModel {
    let root = tempfile::tempdir().unwrap();
    SetupModel::open(test_env(root.path(), root.path()), settings, false)
}

fn panel_text(
    settings: &Settings,
    unicode: bool,
    message: Option<&str>,
    size: (usize, usize),
    selected: usize,
) -> String {
    page_text(settings, unicode, message, size, (selected, false))
}

fn page_text(
    settings: &Settings,
    unicode: bool,
    message: Option<&str>,
    size: (usize, usize),
    (selected, is_in_skins): (usize, bool),
) -> String {
    let painter = Painter::new(ColorMode::TrueColor, unicode);
    let colors = builtin_skin().colors;
    let skins = skins();
    let model = quiet_model(settings);
    let input = SettingsInput {
        skins: &skins,
        settings,
        model: &model,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message,
        new_skin: None,
        is_in_skins,
    };
    place_settings_box(&input, size, selected)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Rig {
    dir: tempfile::TempDir,
    state: SettingsState,
    settings: Settings,
    model: SetupModel,
}

impl Rig {
    fn new() -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let launcher = dir.path().join("launcher");
        let settings = Settings::default();
        let model = SetupModel::open(test_env(dir.path(), &launcher), &settings, false);
        Rig {
            dir,
            state: SettingsState::default(),
            settings,
            model,
        }
    }

    fn launcher_dir(&self) -> std::path::PathBuf {
        self.dir.path().join("launcher")
    }

    fn select(&mut self, row: SetupRow) {
        self.state.selected = self
            .model
            .list_panel_rows()
            .iter()
            .position(|each| *each == row)
            .unwrap();
    }

    fn press(&mut self, event: KeyEvent) -> SettingsStep {
        handle_settings_key(
            &mut self.state,
            &mut self.settings,
            &mut self.model,
            event,
            2,
        )
    }

    fn click(&mut self, choice: Option<usize>) -> SettingsStep {
        click_row(
            &mut self.state,
            &mut self.settings,
            &mut self.model,
            choice,
            2,
        )
    }

    fn saved_animations(&self) -> bool {
        let claude = tempfile::tempdir().unwrap();
        Settings::load(&self.launcher_dir(), claude.path()).animations
    }
}

#[test]
fn enter_space_left_right_flip_a_switch_and_save() {
    let mut rig = Rig::new();
    rig.select(SetupRow::Animations);
    for code in [
        KeyCode::Enter,
        KeyCode::Char(' '),
        KeyCode::Left,
        KeyCode::Right,
    ] {
        let before = rig.settings.animations;
        assert_eq!(rig.press(key(code)), SettingsStep::Redraw, "{code:?}");
        assert_ne!(rig.settings.animations, before, "{code:?}");
        assert_eq!(rig.saved_animations(), rig.settings.animations, "{code:?}");
    }
}

#[test]
fn enter_on_skin_behind_chats_flips_and_saves() {
    let mut rig = Rig::new();
    rig.select(SetupRow::ChatSkin);
    assert!(pointer_row(&rig).contains("Show the skin in chats"));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(!rig.settings.chat_skin);
    let claude = tempfile::tempdir().unwrap();
    let saved = Settings::load(&rig.launcher_dir(), claude.path());
    assert_eq!(saved.chat_skin, rig.settings.chat_skin);
}

#[test]
fn the_new_view_starts_on_and_the_choice_is_saved() {
    let mut rig = Rig::new();
    rig.select(SetupRow::NewView);
    assert!(pointer_row(&rig).contains("● on"));
    rig.press(key(KeyCode::Enter));
    let claude = tempfile::tempdir().unwrap();
    assert!(!Settings::load(&rig.launcher_dir(), claude.path()).new_view);
    assert!(pointer_row(&rig).contains("○ off"));
}

#[test]
fn rows_of_the_new_view_show_only_while_it_is_on() {
    let mut rig = Rig::new();
    assert!(rig.model.list_panel_rows().contains(&SetupRow::Companion));
    assert!(rig.model.list_panel_rows().contains(&SetupRow::ChatAlerts));
    rig.select(SetupRow::NewView);
    rig.press(key(KeyCode::Enter));
    assert!(!rig.model.list_panel_rows().contains(&SetupRow::Companion));
    assert!(!rig.model.list_panel_rows().contains(&SetupRow::ChatAlerts));
}

#[test]
fn the_new_view_stays_on_while_chats_are_open() {
    let mut rig = Rig::new();
    rig.select(SetupRow::NewView);
    rig.state.open_chats = 2;
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::LeaveNewView);
    assert!(rig.settings.new_view);
    rig.state.open_chats = 0;
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(!rig.settings.new_view);
}

#[test]
fn usage_limits_can_be_turned_off_and_the_choice_is_saved() {
    let mut rig = Rig::new();
    rig.select(SetupRow::UsageLimits);
    assert!(pointer_row(&rig).contains("on"));
    rig.press(key(KeyCode::Enter));
    let claude = tempfile::tempdir().unwrap();
    assert!(!Settings::load(&rig.launcher_dir(), claude.path()).usage_limits);
    assert!(pointer_row(&rig).contains("off"));
}

#[test]
fn keep_chats_only_ever_gets_longer() {
    let mut rig = Rig::new();
    rig.select(SetupRow::KeepChats);
    assert!(pointer_row(&rig).contains("30 days"));
    let days = |rig: &Rig| read_keep_limit(&rig.model.env.claude_dir).days;
    let press = |rig: &mut Rig, code| {
        rig.press(key(code));
        days(rig)
    };
    assert_eq!(press(&mut rig, KeyCode::Enter), 90);
    assert_eq!(press(&mut rig, KeyCode::Left), 90);
    let message = rig.state.message.clone().unwrap();
    assert!(message.contains("cleanupPeriodDays"), "{message}");
    assert_eq!(press(&mut rig, KeyCode::Right), 365);
    assert_eq!(press(&mut rig, KeyCode::Right), 3650);
    assert_eq!(press(&mut rig, KeyCode::Right), 3650);
}

#[test]
fn the_rows_follow_their_groups_and_wrap_around() {
    let mut rig = Rig::new();
    let labels = [
        "Skin",
        "Animations",
        "Show the skin in chats",
        "Accounts",
        "Skills",
        "Transfer to another computer",
        "Keep old chats for",
        "Show usage limits",
        "Chats per page",
        "Show on the tab when Claude waits",
        "Agent manager mode",
        "Tell me when a chat needs me",
        "Show the companion",
        "Open by typing ccl or claude-launcher",
        "Look for updates",
        "Look for an update now",
        "Tutorial video",
        "What's new",
        "Report a bug or ask for a feature",
        "Privacy",
    ];
    assert_eq!(rig.model.list_panel_rows().len(), labels.len());
    for label in labels {
        let row = pointer_row(&rig);
        assert!(row.contains(label), "{label}: {row}");
        rig.press(key(KeyCode::Down));
    }
    assert_eq!(rig.state.selected, 0);
}

#[test]
fn accounts_skills_and_transfer_open_with_enter_in_both_views() {
    let mut rig = Rig::new();
    for is_new_view in [true, false] {
        rig.model.has_new_view = is_new_view;
        for (row, tool) in [
            (SetupRow::Accounts, HomeTool::Accounts),
            (SetupRow::Skills, HomeTool::Skills),
            (SetupRow::Transfer, HomeTool::Transfer),
        ] {
            rig.select(row);
            assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OpenTool(tool));
            assert_eq!(rig.press(key(KeyCode::Right)), SettingsStep::Stay);
        }
    }
}

#[test]
fn the_skin_row_opens_the_skins_and_esc_comes_back() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(rig.state.is_in_skins);
    for label in ["synthwave", "mine", "Make a new skin", SKIN_CHAT_LABEL] {
        let row = pointer_row(&rig);
        assert!(row.contains(label), "{label}: {row}");
        rig.press(key(KeyCode::Down));
    }
    assert_eq!(rig.state.selected, 0);
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Redraw);
    assert!(!rig.state.is_in_skins);
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Close);
}

fn pointer_row(rig: &Rig) -> String {
    let page = (rig.state.selected, rig.state.is_in_skins);
    page_text(&rig.settings, true, None, (100, 30), page)
        .lines()
        .find(|line| line.contains('▶'))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn enter_on_skin_activates_it() {
    let mut rig = Rig::new();
    rig.state.is_in_skins = true;
    rig.state.selected = 1;
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Apply(1));
    assert!(rig.settings.animations);
    assert_eq!(rig.press(key(KeyCode::Char(' '))), SettingsStep::Stay);
}

#[test]
fn esc_and_ctrl_o_close() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Close);
    assert_eq!(rig.press(ctrl('o')), SettingsStep::Close);
    assert_eq!(rig.press(ctrl('c')), SettingsStep::Close);
    assert_eq!(rig.press(key(KeyCode::F(1))), SettingsStep::Stay);
}

#[test]
fn ctrl_a_still_flips_animations() {
    let mut rig = Rig::new();
    assert_eq!(rig.press(ctrl('a')), SettingsStep::Redraw);
    assert!(!rig.settings.animations);
}

#[test]
fn switch_rows_show_state_and_only_the_selected_hint() {
    let mut settings = Settings {
        new_view: false,
        ..Settings::default()
    };
    let on = panel_text(&settings, true, None, (100, 50), 1);
    assert!(on.contains("● on"), "{on}");
    assert!(on.contains("The intro, the goodbye"), "{on}");
    assert!(!on.contains("Your skin also shows"), "{on}");
    assert!(on.contains("○ off"), "{on}");
    settings.animations = false;
    settings.chat_skin = false;
    settings.usage_limits = false;
    settings.chat_alerts = false;
    settings.companion = false;
    settings.update_check = false;
    let off = panel_text(&settings, true, None, (100, 50), 0);
    assert!(!off.contains("● on"), "{off}");
}

#[test]
fn ascii_mode_uses_brackets() {
    let mut settings = Settings::default();
    let on = panel_text(&settings, false, None, (100, 50), 0);
    assert!(on.contains("[x] on"), "{on}");
    assert!(on.contains("[~] launcher chats"), "{on}");
    assert!(on.is_ascii());
    settings.animations = false;
    let off = panel_text(&settings, false, None, (100, 50), 0);
    assert!(off.contains("[ ] off"), "{off}");
}

#[test]
fn save_failure_shows_message() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let mut state = SettingsState::default();
    let mut settings = Settings::default();
    let mut model = SetupModel::open(test_env(root.path(), &blocked), &settings, false);
    state.selected = 1;
    handle_settings_key(
        &mut state,
        &mut settings,
        &mut model,
        key(KeyCode::Enter),
        2,
    );
    let message = state.message.clone().unwrap();
    assert!(message.starts_with("claude-launcher: could not save settings to "));
    let text = panel_text(&settings, true, Some(&message), (160, 50), 0);
    assert!(text.contains("could not save settings"), "{text}");
}

#[test]
fn renders_every_size_without_panic() {
    let skins = skins();
    let colors = builtin_skin().colors;
    for unicode in [true, false] {
        let painter = Painter::new(ColorMode::TrueColor, unicode);
        let settings = Settings::default();
        let model = quiet_model(&settings);
        let message = "claude-launcher: could not save settings to /x/settings.toml: denied";
        for (width, height) in (1..=120).flat_map(|w| (1..=40).map(move |h| (w, h))) {
            for (selected, is_in_skins) in [(0, false), (8, false), (3, true)] {
                let input = SettingsInput {
                    skins: &skins,
                    settings: &settings,
                    model: &model,
                    active_skin: "synthwave",
                    colors: &colors,
                    painter: &painter,
                    message: Some(message),
                    new_skin: None,
                    is_in_skins,
                };
                let placed = place_settings_box(&input, (width, height), selected);
                assert!(placed.rows.len() <= height);
                assert!(placed.top + placed.rows.len() <= height.max(1));
            }
        }
    }
}

#[test]
fn applying_the_active_skin_changes_nothing() {
    let skins = [entry("synthwave"), entry("mine")];
    assert_eq!(pick_new_skin(&skins, 1, "mine"), None);
    assert_eq!(
        pick_new_skin(&skins, 0, "mine"),
        Some("synthwave".to_string())
    );
    assert_eq!(pick_new_skin(&skins, 5, "mine"), None);
}

#[test]
fn menu_skins_add_a_missing_active_skin_with_its_issues() {
    let launcher = tempfile::tempdir().unwrap();
    let issue = SkinIssue {
        path: "skin".to_string(),
        message: "no skin named `mine` was found".to_string(),
    };
    let context = StatusContext {
        launcher_dir: launcher.path(),
        active_skin: "mine",
        skin_issues: std::slice::from_ref(&issue),
    };
    let skins = list_menu_skins(&context);
    let (added, builtins) = skins.split_last().unwrap();
    assert!(builtins.iter().all(|entry| entry.builtin));
    assert_eq!(added.name, "mine");
    assert_eq!(added.issues, vec![issue]);
}

#[test]
fn menu_skins_do_not_repeat_an_installed_active_skin() {
    let launcher = tempfile::tempdir().unwrap();
    let folder = launcher.path().join("skins").join("mine");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("skin.toml"), "author = \"Me\"").unwrap();
    let context = StatusContext {
        launcher_dir: launcher.path(),
        active_skin: "mine",
        skin_issues: &[],
    };
    let names: Vec<String> = list_menu_skins(&context)
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(
        names,
        [
            "synthwave",
            "bubblegum",
            "bubblegum-dark",
            "voyage",
            "medieval",
            "mine"
        ]
    );
}

#[test]
fn skin_rows_show_active_issues_and_override() {
    let broken = SkinEntry {
        issues: vec![SkinIssue {
            path: "layer".to_string(),
            message: "logo.png missing".to_string(),
        }],
        ..entry("broken")
    };
    let overriding = SkinEntry {
        builtin: false,
        ..entry("synthwave")
    };
    let painter = Painter::new(ColorMode::TrueColor, true);
    let colors = builtin_skin().colors;
    let settings = Settings::default();
    let model = quiet_model(&settings);
    let skins = [overriding, broken];
    let input = SettingsInput {
        skins: &skins,
        settings: &settings,
        model: &model,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message: None,
        new_skin: None,
        is_in_skins: true,
    };
    let text = place_settings_box(&input, (100, 50), 0)
        .rows
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("in use"), "{text}");
    assert!(text.contains("(overrides built-in)"), "{text}");
    assert!(text.contains("logo.png missing"), "{text}");
}

#[test]
fn the_panel_lists_its_rows_in_groups() {
    let settings = Settings {
        new_view: true,
        ..Settings::default()
    };
    let text = panel_text(&settings, true, None, (100, 50), 0);
    let mut from = 0;
    for expected in [
        "LOOK",
        "synthwave ›",
        "CHATS",
        "launcher chats",
        "AGENT MANAGER MODE",
        "├ Tell me when a chat needs me",
        "└ Show the companion",
        "THIS COMPUTER",
        "Open by typing ccl or claude-launcher",
        "HELP",
    ] {
        let found = text[from..].find(expected);
        assert!(found.is_some(), "{expected}: {text}");
        from += found.unwrap();
    }
    assert!(
        !text.contains("Show in the Windows Terminal menu"),
        "{text}"
    );
}

#[test]
fn changing_tab_status_in_the_panel_applies_at_once() {
    let mut rig = Rig::new();
    rig.select(SetupRow::TabStatus);
    assert_eq!(rig.press(key(KeyCode::Char(' '))), SettingsStep::Redraw);
    assert_eq!(
        rig.settings.tab_status,
        crate::settings::TabStatus::Everywhere
    );
    let claude = rig.dir.path().join("home").join(".claude");
    assert!(claude.join("settings.json").is_file());
    assert_eq!(rig.press(key(KeyCode::Left)), SettingsStep::Redraw);
    assert_eq!(
        rig.settings.tab_status,
        crate::settings::TabStatus::Launcher
    );
}

#[test]
fn a_failed_row_shows_its_reason_and_changes_nothing_else() {
    let mut rig = Rig::new();
    let blocked = rig.dir.path().join("home").join(".local");
    std::fs::create_dir_all(rig.dir.path().join("home")).unwrap();
    std::fs::write(&blocked, "a file").unwrap();
    rig.select(SetupRow::Ccl);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(!rig.model.wanted.ccl_on);
    let failure = rig.model.describe_row(SetupRow::Ccl).failure.unwrap();
    assert!(failure.contains("could not"), "{failure}");
}

#[test]
fn the_panel_shows_the_version_in_unicode_and_ascii() {
    let version = format!("version {}", env!("CARGO_PKG_VERSION"));
    for unicode in [true, false] {
        let text = panel_text(&Settings::default(), unicode, None, (100, 50), 0);
        for expected in ["Look for updates", "What's new", &version] {
            assert!(text.contains(expected), "{unicode} {expected}: {text}");
        }
    }
    let ascii = panel_text(&Settings::default(), false, None, (100, 50), 0);
    assert!(ascii.is_ascii(), "{ascii}");
}

#[test]
fn toggling_update_checks_flips_and_saves_the_setting() {
    let mut rig = Rig::new();
    rig.select(SetupRow::AutoUpdate);
    assert!(rig.settings.update_check);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(!rig.settings.update_check);
    let claude = tempfile::tempdir().unwrap();
    assert!(!Settings::load(&rig.launcher_dir(), claude.path()).update_check);
    assert_eq!(rig.press(key(KeyCode::Char(' '))), SettingsStep::Redraw);
    assert!(rig.settings.update_check);
}

#[test]
fn enter_on_check_now_asks_for_a_check() {
    let mut rig = Rig::new();
    rig.select(SetupRow::CheckNow);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::CheckUpdates);
    assert_eq!(rig.press(key(KeyCode::Char(' '))), SettingsStep::Stay);
}

#[test]
fn enter_on_check_now_after_a_find_offers_the_update() {
    let mut rig = Rig::new();
    rig.select(SetupRow::CheckNow);
    rig.state.found_update = Some("9.9.9".to_string());
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OfferUpdate);
}

#[test]
fn enter_on_the_tutorial_row_opens_it() {
    let mut rig = Rig::new();
    rig.select(SetupRow::Tutorial);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OpenTutorial);
}

#[test]
fn enter_on_the_privacy_row_opens_the_page() {
    let mut rig = Rig::new();
    rig.select(SetupRow::Privacy);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OpenPrivacy);
}

#[test]
fn enter_on_whats_new_opens_the_page() {
    let mut rig = Rig::new();
    rig.select(SetupRow::WhatsNew);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OpenWhatsNew);
}

#[test]
fn the_check_messages_render_in_the_footer() {
    use super::updates_rows::describe_check;
    let results = [
        (
            Ok("9.9.9".to_string()),
            "claude-launcher 9.9.9 is out. Press enter to see it.",
        ),
        (Ok("1.0.5".to_string()), "You have the newest version."),
        (
            Err("no network".to_string()),
            "Could not check, no network.",
        ),
    ];
    for (result, expected) in results {
        let outcome = describe_check(&result, "1.0.5");
        let text = panel_text(
            &Settings::default(),
            true,
            Some(&outcome.message),
            (120, 50),
            0,
        );
        assert!(text.contains(expected), "{expected}: {text}");
    }
}

impl Rig {
    fn select_skin_chat_row(&mut self) {
        self.state.is_in_skins = true;
        self.state.selected = 3;
    }
}

#[test]
fn the_last_skins_row_offers_the_claude_skin_chat() {
    let settings = Settings::default();
    let text = page_text(&settings, true, None, (100, 50), (0, true));
    let lines: Vec<&str> = text.lines().collect();
    let label_line = lines.iter().position(|line| line.contains(SKIN_CHAT_LABEL));
    let mine_line = lines.iter().position(|line| line.contains("mine"));
    assert!(label_line > mine_line, "{text}");
}

#[test]
fn enter_on_the_skin_chat_row_installs_the_skill_then_asks_twice() {
    let mut rig = Rig::new();
    rig.select_skin_chat_row();
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    let skill = crate::skin::skill::find_skill_dir(&rig.model.env.claude_dir);
    assert!(skill.join("SKILL.md").is_file());
    assert_eq!(
        rig.state.message,
        Some(
            "Claude learned how to make skins. Start a chat for it now? Enter is yes, Esc is no."
                .to_string()
        )
    );
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::StartSkinChat);
}

#[test]
fn an_up_to_date_skill_is_kept_and_the_prompt_says_so() {
    let mut rig = Rig::new();
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Esc));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert_eq!(
        rig.state.message.as_deref(),
        Some("Claude knows how to make skins. Start a chat for it now? Enter is yes, Esc is no.")
    );
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::StartSkinChat);
}

#[test]
fn esc_on_the_skin_chat_prompt_clears_it_and_keeps_the_panel_open() {
    let mut rig = Rig::new();
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Redraw);
    assert_eq!(rig.state.message, None);
    assert!(rig.state.is_in_skins);
}

#[test]
fn moving_away_from_the_skin_chat_prompt_drops_it() {
    let mut rig = Rig::new();
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert_eq!(rig.press(key(KeyCode::Up)), SettingsStep::Redraw);
    assert_eq!(rig.state.message, None);
    assert_eq!(rig.press(key(KeyCode::Up)), SettingsStep::Redraw);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Apply(1));
}

#[test]
fn a_failed_install_shows_the_error_and_never_starts_the_chat() {
    let mut rig = Rig::new();
    let claude = rig.model.env.claude_dir.clone();
    std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
    std::fs::write(&claude, "not a folder").unwrap();
    rig.select_skin_chat_row();
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    let message = rig.state.message.clone().unwrap();
    assert!(message.starts_with("could not create "), "{message}");
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
}

#[test]
fn a_long_prompt_message_is_wrapped_into_the_panel() {
    let settings = Settings::default();
    let message = "Installed the ccl-skin skill to /home/someone/.claude/skills/ccl-skin. Open a new chat named CCL Skin Creation now? Enter is yes, Esc is no.";
    let text = panel_text(&settings, true, Some(message), (100, 50), 0);
    assert!(text.contains("Esc is no."), "{text}");
    assert!(text.contains("Installed the ccl-skin skill"), "{text}");
}

fn write_foreign_skill(rig: &Rig) -> std::path::PathBuf {
    crate::skills::plugin::prepare_plugin(&rig.model.env.claude_dir).unwrap();
    let folder = crate::skin::skill::find_skill_dir(&rig.model.env.claude_dir);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), "---\nname: ccl-skin\n---\nmine\n").unwrap();
    folder
}

#[test]
fn a_skill_that_is_not_ours_asks_before_it_is_replaced() {
    let mut rig = Rig::new();
    let folder = write_foreign_skill(&rig);
    rig.select_skin_chat_row();
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert_eq!(
        rig.state.message,
        Some(format!(
            "{} has a skill that claude-launcher did not write. Replace it? Enter is yes, Esc is no.",
            folder.display()
        ))
    );
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Redraw);
    assert_eq!(rig.state.message, None);
    assert_eq!(
        std::fs::read_to_string(folder.join("SKILL.md")).unwrap(),
        "---\nname: ccl-skin\n---\nmine\n"
    );
}

#[test]
fn the_skill_of_an_older_launcher_is_only_replaced_after_a_yes() {
    for (answer, news, has_old) in [
        (KeyCode::Enter, "Claude has the newest way", false),
        (KeyCode::Esc, "Your skill stays as it is.", true),
    ] {
        let mut rig = Rig::new();
        let claude = rig.model.env.claude_dir.clone();
        let old = claude.join("skills").join("ccl-skin");
        std::fs::create_dir_all(&old).unwrap();
        let text = "---\nname: ccl-skin\nmetadata:\n  version: \"3\"\n---\n<!-- ccl-skin skill written by claude-launcher 1.1.5 -->\n";
        std::fs::write(old.join("SKILL.md"), text).unwrap();
        rig.select_skin_chat_row();
        rig.press(key(KeyCode::Enter));
        let question = rig.state.message.clone().unwrap();
        assert!(question.contains("has an update"), "{question}");
        assert!(old.join("SKILL.md").is_file());
        rig.press(key(answer));
        let offer = rig.state.message.clone().unwrap();
        assert!(offer.starts_with(news), "{offer}");
        assert_eq!(old.join("SKILL.md").is_file(), has_old);
        assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::StartSkinChat);
    }
}

#[test]
fn a_click_on_a_row_never_answers_a_question() {
    let mut rig = Rig::new();
    let folder = write_foreign_skill(&rig);
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert!(rig.state.is_asking_skin_chat());
    assert_eq!(rig.click(Some(1)), SettingsStep::Apply(1));
    assert!(!rig.state.is_asking_skin_chat());
    assert_eq!(
        std::fs::read_to_string(folder.join("SKILL.md")).unwrap(),
        "---\nname: ccl-skin\n---\nmine\n"
    );
}

#[test]
fn a_click_picks_where_a_new_skin_starts() {
    let mut rig = Rig::new();
    rig.state.is_in_skins = true;
    rig.click(Some(2));
    assert_eq!(rig.state.new_skin, Some(NewSkinFlow::Start(0)));
    for outside in [None, Some(0), Some(2), Some(99)] {
        assert_eq!(rig.click(outside), SettingsStep::Stay);
    }
    rig.click(Some(4));
    assert!(matches!(
        &rig.state.new_skin,
        Some(NewSkinFlow::Name {
            start: StartingPoint::Builtin(_),
            ..
        })
    ));
}

#[test]
fn replacing_a_foreign_skill_writes_ours_then_offers_the_chat() {
    let mut rig = Rig::new();
    write_foreign_skill(&rig);
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(matches!(
        crate::skin::skill::read_skill_state(&rig.model.env.claude_dir),
        crate::skin::skill::SkillState::Ours(_)
    ));
    let message = rig.state.message.clone().unwrap();
    assert!(
        message.starts_with("Claude has the newest way"),
        "{message}"
    );
    assert!(message.ends_with("Enter is yes, Esc is no."), "{message}");
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::StartSkinChat);
}

#[test]
fn wheel_click_or_a_new_message_ends_the_skin_chat_prompt() {
    let mut rig = Rig::new();
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert!(rig.state.is_asking_skin_chat());
    rig.state.drop_skin_chat_prompt();
    assert!(!rig.state.is_asking_skin_chat());
    assert_eq!(rig.state.message, None);
    rig.press(key(KeyCode::Enter));
    rig.state.message = Some("something else".to_string());
    assert!(!rig.state.is_asking_skin_chat());
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
}

#[path = "skin_editor_rows_tests.rs"]
mod skin_editor_rows_tests;
