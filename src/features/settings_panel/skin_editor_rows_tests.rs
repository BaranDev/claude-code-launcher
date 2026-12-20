use super::skin_editor_rows::{
    NewSkinFlow, finish_editor, finish_use_skin, take_editor_request, take_used_skin,
};
use super::*;
use crate::features::skin_editor::doc::save_doc;
use crate::features::skin_editor::start::{StartingPoint, open_doc};
use crate::features::skin_editor::state::EditorExit;

const CREATE_LABEL: &str = "Create new skin";

impl Rig {
    fn select_create_row(&mut self) {
        self.state.selected = self.model.list_panel_rows().len() + 2;
    }

    fn type_text(&mut self, text: &str) {
        for glyph in text.chars() {
            self.press(key(KeyCode::Char(glyph)));
        }
    }
}

fn panel_with_flow(flow: &NewSkinFlow) -> String {
    panel_with_flow_at(flow, (100, 40), 0)
}

fn panel_with_flow_at(flow: &NewSkinFlow, size: (usize, usize), selected: usize) -> String {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let colors = builtin_skin().colors;
    let skins = skins();
    let settings = Settings::default();
    let model = quiet_model(&settings);
    let input = SettingsInput {
        skins: &skins,
        settings: &settings,
        model: &model,
        active_skin: "synthwave",
        colors: &colors,
        painter: &painter,
        message: None,
        new_skin: Some(flow),
    };
    place_settings_box(&input, size, selected)
        .rows
        .iter()
        .map(|row| visible_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_create_row_sits_above_the_claude_row() {
    let settings = Settings::default();
    let text = panel_text(&settings, true, None, (100, 30), 0);
    let lines: Vec<&str> = text.lines().collect();
    let create = lines.iter().position(|line| line.contains(CREATE_LABEL));
    let chat = lines.iter().position(|line| line.contains(SKIN_CHAT_LABEL));
    assert!(create.is_some(), "{text}");
    assert_eq!(create.map(|at| at + 1), chat, "{text}");
}

#[test]
fn create_row_asks_start_then_name() {
    let mut rig = Rig::new();
    rig.select_create_row();
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert_eq!(rig.state.new_skin, Some(NewSkinFlow::Start(0)));
    let flow = rig.state.new_skin.clone().unwrap();
    let text = panel_with_flow(&flow);
    for label in ["Copy current", "Synthwave", "Bubblegum", "Voyage", "Blank"] {
        assert!(text.contains(label), "{label} missing:\n{text}");
    }
    rig.press(key(KeyCode::Down));
    rig.press(key(KeyCode::Down));
    assert_eq!(rig.state.new_skin, Some(NewSkinFlow::Start(2)));
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    rig.type_text("a b");
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    let message = rig.state.message.clone().unwrap();
    assert!(message.contains("not a valid skin name"), "{message}");
    rig.press(key(KeyCode::Backspace));
    rig.press(key(KeyCode::Backspace));
    rig.type_text("-x");
    let named = panel_with_flow(rig.state.new_skin.as_ref().unwrap());
    assert!(named.contains("Name  a-x_"), "{named}");
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::OpenEditor);
    assert_eq!(
        take_editor_request(&mut rig.state),
        Some((
            StartingPoint::Builtin("bubblegum".to_string()),
            "a-x".to_string()
        ))
    );
    assert_eq!(rig.state.new_skin, None);
}

#[test]
fn the_start_choices_run_copy_current_builtins_blank() {
    let mut rig = Rig::new();
    rig.select_create_row();
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Enter));
    rig.type_text("one");
    rig.press(key(KeyCode::Enter));
    assert_eq!(
        take_editor_request(&mut rig.state),
        Some((StartingPoint::CopyActive, "one".to_string()))
    );
    rig.select_create_row();
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Up));
    rig.press(key(KeyCode::Enter));
    rig.type_text("two");
    rig.press(key(KeyCode::Enter));
    assert_eq!(
        take_editor_request(&mut rig.state),
        Some((StartingPoint::Blank, "two".to_string()))
    );
}

#[test]
fn esc_steps_back_through_the_questions() {
    let mut rig = Rig::new();
    rig.select_create_row();
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Esc));
    assert_eq!(rig.state.new_skin, Some(NewSkinFlow::Start(0)));
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Redraw);
    assert_eq!(rig.state.new_skin, None);
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Close);
}

#[test]
fn a_name_that_exists_is_refused() {
    let mut rig = Rig::new();
    let skins_dir = rig.launcher_dir().join("skins");
    std::fs::create_dir_all(&skins_dir).unwrap();
    std::fs::write(skins_dir.join("taken.cclskin"), "x").unwrap();
    rig.select_create_row();
    rig.press(key(KeyCode::Enter));
    rig.press(key(KeyCode::Enter));
    rig.type_text("taken");
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::Redraw);
    assert!(rig.state.message.unwrap().contains("already exists"));
}

#[test]
fn save_then_use_switches_the_active_skin() {
    let mut rig = Rig::new();
    let launcher = rig.launcher_dir();
    let mut doc = open_doc(StartingPoint::Blank, "mine2", &launcher, "synthwave").unwrap();
    doc.is_dirty = true;
    save_doc(&mut doc, &launcher).unwrap();
    finish_editor(
        &mut rig.state,
        &rig.model,
        EditorExit::Saved("mine2".to_string()),
    );
    assert_eq!(
        rig.state.message.as_deref(),
        Some("Use mine2 now? enter yes, esc no")
    );
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::UseNewSkin);
    let result = finish_use_skin(&mut rig.state);
    assert_eq!(result, SettingsResult::SwitchSkin("mine2".to_string()));
    assert!(crate::skin::try_load_skin("mine2", &launcher).is_ok());
}

#[test]
fn esc_on_the_use_question_keeps_the_skin_and_the_panel() {
    let mut rig = Rig::new();
    finish_editor(
        &mut rig.state,
        &rig.model,
        EditorExit::Saved("mine2".to_string()),
    );
    assert_eq!(rig.press(key(KeyCode::Esc)), SettingsStep::Redraw);
    assert_eq!(rig.state.message, None);
    assert_eq!(take_used_skin(&mut rig.state), None);
}

#[test]
fn closing_the_editor_leaves_no_question() {
    let mut rig = Rig::new();
    finish_editor(&mut rig.state, &rig.model, EditorExit::Closed);
    assert_eq!(rig.state.message, None);
}

#[test]
fn asking_claude_from_the_editor_opens_the_skin_chat_question() {
    let mut rig = Rig::new();
    finish_editor(&mut rig.state, &rig.model, EditorExit::AskClaude);
    assert!(rig.state.is_asking_skin_chat());
    assert_eq!(rig.press(key(KeyCode::Enter)), SettingsStep::StartSkinChat);
}

#[test]
fn the_name_row_stays_visible_on_a_short_terminal() {
    let settings = Settings::default();
    let create_row = quiet_model(&settings).list_panel_rows().len() + 2;
    let flow = NewSkinFlow::Name {
        start: StartingPoint::Blank,
        typed: "abc".to_string(),
    };
    let text = panel_with_flow_at(&flow, (100, 24), create_row);
    assert!(text.contains("Name  abc_"), "{text}");
    assert!(!text.contains("Name:"), "{text}");
}
