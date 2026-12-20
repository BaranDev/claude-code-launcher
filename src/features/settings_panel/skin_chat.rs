use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent};

use super::setup_rows::SetupModel;
use super::{SettingsState, SettingsStep};
use crate::skin::skill::install_skill;

pub const SKIN_CHAT_LABEL: &str = "Have Claude create a Claude Launcher skin for you";

pub fn start_skin_chat_prompt(state: &mut SettingsState, model: &SetupModel) -> SettingsStep {
    let fallback = Path::new("claude-launcher");
    let exe = model.env.current_exe.as_deref().unwrap_or(fallback);
    match install_skill(&model.env.claude_dir, exe) {
        Ok(folder) => {
            state.message = Some(format!(
                "Installed the ccl-skin skill to {}. Open a new chat named CCL Skin Creation now? enter yes, esc no",
                folder.display()
            ));
            state.is_asking_skin_chat = true;
        }
        Err(error) => state.message = Some(error),
    }
    SettingsStep::Redraw
}

pub fn answer_skin_chat_prompt(state: &mut SettingsState, key: KeyEvent) -> Option<SettingsStep> {
    if !state.is_asking_skin_chat {
        return None;
    }
    state.is_asking_skin_chat = false;
    match key.code {
        KeyCode::Enter => Some(SettingsStep::StartSkinChat),
        KeyCode::Esc => {
            state.message = None;
            Some(SettingsStep::Redraw)
        }
        _ => {
            state.message = None;
            None
        }
    }
}

pub fn is_wide_message(message: &str, inner_width: usize) -> bool {
    crate::text::width(message) > inner_width
}
