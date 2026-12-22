use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::setup_rows::{SetupModel, SetupRow};
use super::*;
use crate::chats::retention::read_keep_limit;
use crate::features::panel::StatusContext;
use crate::setup::env::SetupEnv;
use crate::skin::{SkinEntry, SkinIssue, builtin_skin};
use crate::term::{ColorMode, Painter};

const SKIN_CHAT_LABEL: &str = "Have Claude create a Claude Launcher skin for you";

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
    assert!(pointer_row(&rig).contains("Skin behind chats"));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(!rig.settings.chat_skin);
    let claude = tempfile::tempdir().unwrap();
    let saved = Settings::load(&rig.launcher_dir(), claude.path());
    assert_eq!(saved.chat_skin, rig.settings.chat_skin);
}

#[test]
fn the_new_view_starts_off_and_the_choice_is_saved() {
    let mut rig = Rig::new();
    rig.select(SetupRow::NewView);
    assert!(pointer_row(&rig).contains("off"));
    rig.press(key(KeyCode::Enter));
    let claude = tempfile::tempdir().unwrap();
    assert!(Settings::load(&rig.launcher_dir(), claude.path()).new_view);
    assert!(pointer_row(&rig).contains("on"));
}

#[test]
fn rows_of_the_new_view_show_only_while_it_is_on() {
    let mut rig = Rig::new();
    assert!(!rig.model.list_panel_rows().contains(&SetupRow::Companion));
    rig.select(SetupRow::NewView);
    rig.press(key(KeyCode::Enter));
    assert!(rig.model.list_panel_rows().contains(&SetupRow::Companion));
    assert!(rig.model.list_panel_rows().contains(&SetupRow::ChatAlerts));
}

#[test]
fn the_new_view_stays_on_while_chats_are_open() {
    let mut rig = Rig::new();
    rig.select(SetupRow::NewView);
    rig.press(key(KeyCode::Enter));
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
fn up_down_skip_headings() {
    let mut rig = Rig::new();
    let row_count = rig.model.list_panel_rows().len();
    assert_eq!(row_count, 12);
    for _ in 0..row_count {
        rig.press(key(KeyCode::Down));
    }
    assert_eq!(rig.state.selected, row_count);
    let skin_row = pointer_row(&rig);
    assert!(skin_row.contains("synthwave"), "{skin_row}");
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, row_count - 1);
    assert!(pointer_row(&rig).contains("Report a bug or request a feature"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("What's new"));
    for _ in 0..3 {
        rig.press(key(KeyCode::Up));
    }
    assert!(pointer_row(&rig).contains("New view (experimental)"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Usage limits"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Keep chats for"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Chats per page"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Skin behind chats"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Animations"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("Tab status"));
    rig.press(key(KeyCode::Up));
    assert!(pointer_row(&rig).contains("ccl and claude-launcher commands"));
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, row_count + 3);
    assert!(pointer_row(&rig).contains(SKIN_CHAT_LABEL));
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, row_count + 2);
    assert!(pointer_row(&rig).contains("Create new skin"));
    rig.press(key(KeyCode::Up));
    assert_eq!(rig.state.selected, row_count + 1);
    assert!(pointer_row(&rig).contains("mine"));
}

fn pointer_row(rig: &Rig) -> String {
    panel_text(&rig.settings, true, None, (100, 30), rig.state.selected)
        .lines()
        .find(|line| line.contains('▸'))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn enter_on_skin_activates_it() {
    let mut rig = Rig::new();
    rig.state.selected = rig.model.list_panel_rows().len() + 1;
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
fn switch_rows_show_state_and_hint() {
    let mut settings = Settings::default();
    let on = panel_text(&settings, true, None, (100, 50), 0);
    assert!(on.contains("● on"), "{on}");
    assert!(on.contains("intro, outro and the sun"), "{on}");
    assert!(on.contains("Skins"), "{on}");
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
    let on = panel_text(&settings, false, None, (100, 30), 0);
    assert!(on.contains("[x] on"), "{on}");
    assert!(on.contains("[~] launcher chats"), "{on}");
    assert!(on.is_ascii());
    settings.animations = false;
    let off = panel_text(&settings, false, None, (100, 30), 0);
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
    state.selected = 2;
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
        let input = SettingsInput {
            skins: &skins,
            settings: &settings,
            model: &model,
            active_skin: "synthwave",
            colors: &colors,
            painter: &painter,
            message: Some(message),
            new_skin: None,
        };
        for width in 1..=120 {
            for height in 1..=40 {
                for selected in [0, 3, 3 + skins.len() + 3] {
                    let placed = place_settings_box(&input, (width, height), selected);
                    assert!(placed.rows.len() <= height);
                    assert!(placed.top + placed.rows.len() <= height.max(1));
                }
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
    assert_eq!(skins.len(), 4);
    assert!(skins[..3].iter().all(|entry| entry.builtin));
    assert_eq!(skins[3].name, "mine");
    assert_eq!(skins[3].issues, vec![issue]);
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
    assert_eq!(names, ["synthwave", "bubblegum", "voyage", "mine"]);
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
    };
    let text = place_settings_box(&input, (100, 50), 0)
        .rows
        .iter()
        .map(|line| visible_text(line))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("active"), "{text}");
    assert!(text.contains("(overrides built-in)"), "{text}");
    assert!(text.contains("logo.png missing"), "{text}");
}

#[test]
fn the_panel_lists_the_setup_rows_under_two_headings() {
    let text = panel_text(&Settings::default(), true, None, (100, 50), 0);
    for expected in [
        "ON THIS COMPUTER",
        "ccl and claude-launcher commands",
        "type ccl in any terminal to open the launcher",
        "Tab status",
        "launcher chats",
        "IN THE LAUNCHER",
        "Animations",
        "Skins",
    ] {
        assert!(text.contains(expected), "{expected}: {text}");
    }
    assert!(!text.contains("Terminal profile"), "{text}");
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
fn the_panel_shows_the_updates_section_in_unicode_and_ascii() {
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    for unicode in [true, false] {
        let text = panel_text(&Settings::default(), unicode, None, (100, 50), 0);
        for expected in [
            "Updates",
            "Update checks",
            "Check now",
            "What's new",
            &version,
        ] {
            assert!(text.contains(expected), "{unicode} {expected}: {text}");
        }
        assert!(text.find("Animations").unwrap() < text.find("Updates").unwrap());
        assert!(text.find("Version").unwrap() < text.find("Skins").unwrap());
    }
    let ascii = panel_text(&Settings::default(), false, None, (100, 50), 0);
    assert!(ascii.is_ascii(), "{ascii}");
}

#[test]
fn button_rows_show_an_enter_hint() {
    let text = panel_text(&Settings::default(), true, None, (100, 50), 0);
    let line = text
        .lines()
        .find(|line| line.contains("Check now"))
        .unwrap();
    assert!(
        line.trim_end()
            .trim_end_matches('│')
            .trim_end()
            .ends_with("enter"),
        "{line}"
    );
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
        self.state.selected = self.model.list_panel_rows().len() + 3;
    }
}

#[test]
fn the_last_skins_row_offers_the_claude_skin_chat() {
    let settings = Settings::default();
    let text = panel_text(&settings, true, None, (100, 50), 0);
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
        Some(format!(
            "Installed version {} of the ccl-skin skill to {}. Open a new chat named CCL Skin Creation now? enter yes, esc no",
            crate::skin::skill::SKILL_VERSION,
            skill.display()
        ))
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
        Some(
            format!(
                "The ccl-skin skill is up to date at version {}. Open a new chat named CCL Skin Creation now? enter yes, esc no",
                crate::skin::skill::SKILL_VERSION
            )
            .as_str()
        )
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
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Close);
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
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
    let message = "Installed the ccl-skin skill to /home/someone/.claude/skills/ccl-skin. Open a new chat named CCL Skin Creation now? enter yes, esc no";
    let text = panel_text(&settings, true, Some(message), (100, 50), 0);
    assert!(text.contains("esc no"), "{text}");
    assert!(text.contains("Installed the ccl-skin skill"), "{text}");
}

fn write_foreign_skill(rig: &Rig) -> std::path::PathBuf {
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
            "A ccl-skin skill that claude-launcher did not write is in {}. Replace it with version {}? enter yes, esc no",
            folder.display(),
            crate::skin::skill::SKILL_VERSION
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
fn replacing_a_foreign_skill_writes_ours_then_offers_the_chat() {
    let mut rig = Rig::new();
    let folder = write_foreign_skill(&rig);
    rig.select_skin_chat_row();
    rig.press(key(KeyCode::Enter));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(matches!(
        crate::skin::skill::read_skill_state(&rig.model.env.claude_dir),
        crate::skin::skill::SkillState::Ours(_)
    ));
    let message = rig.state.message.clone().unwrap();
    assert!(
        message.starts_with(&format!(
            "Updated the ccl-skin skill in {}",
            folder.display()
        )),
        "{message}"
    );
    assert!(
        message.ends_with("Open a new chat named CCL Skin Creation now? enter yes, esc no"),
        "{message}"
    );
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
