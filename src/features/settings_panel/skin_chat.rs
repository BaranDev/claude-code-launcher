use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent};

use super::setup_rows::SetupModel;
use super::{SettingsState, SettingsStep};
use crate::skin::skill::{
    SKILL_VERSION, SkillInstall, SkillState, find_skill_dir, install_skill, read_skill_state,
    replace_skill,
};

fn find_launcher_exe(model: &SetupModel) -> &Path {
    model
        .env
        .current_exe
        .as_deref()
        .unwrap_or(Path::new("claude-launcher"))
}

fn ask(state: &mut SettingsState, prompt: String, is_replacing_skill: bool) {
    state.message = Some(prompt.clone());
    state.skin_chat_prompt = Some(prompt);
    state.is_replacing_skill = is_replacing_skill;
}

pub fn start_skin_chat_prompt(state: &mut SettingsState, model: &SetupModel) -> SettingsStep {
    if read_skill_state(&model.env.claude_dir) == SkillState::Theirs {
        let folder = find_skill_dir(&model.env.claude_dir);
        let prompt = format!(
            "A ccl-skin skill that claude-launcher did not write is in {}. Replace it with version {SKILL_VERSION}? enter yes, esc no",
            folder.display()
        );
        ask(state, prompt, true);
        return SettingsStep::Redraw;
    }
    let installed = install_skill(&model.env.claude_dir, find_launcher_exe(model));
    offer_skin_chat(state, installed)
}

fn offer_skin_chat(
    state: &mut SettingsState,
    installed: Result<(PathBuf, SkillInstall), String>,
) -> SettingsStep {
    match installed {
        Ok((folder, outcome)) => {
            let prompt = format!(
                "{} Open a new chat named CCL Skin Creation now? enter yes, esc no",
                describe_skill_install(outcome, &folder)
            );
            ask(state, prompt, false);
        }
        Err(error) => state.message = Some(error),
    }
    SettingsStep::Redraw
}

fn describe_skill_install(outcome: SkillInstall, folder: &Path) -> String {
    match outcome {
        SkillInstall::Installed => format!(
            "Installed version {SKILL_VERSION} of the ccl-skin skill to {}.",
            folder.display()
        ),
        SkillInstall::Updated => format!(
            "Updated the ccl-skin skill in {} to version {SKILL_VERSION}.",
            folder.display()
        ),
        SkillInstall::Current => {
            format!("The ccl-skin skill is up to date at version {SKILL_VERSION}.")
        }
    }
}

pub fn answer_skin_chat_prompt(
    state: &mut SettingsState,
    model: &SetupModel,
    key: KeyEvent,
) -> Option<SettingsStep> {
    if !state.is_asking_skin_chat() {
        return None;
    }
    state.skin_chat_prompt = None;
    let is_replacing_skill = std::mem::take(&mut state.is_replacing_skill);
    match (key.code, is_replacing_skill) {
        (KeyCode::Enter, true) => {
            let replaced = replace_skill(&model.env.claude_dir, find_launcher_exe(model));
            Some(offer_skin_chat(state, replaced))
        }
        (KeyCode::Enter, false) => Some(SettingsStep::StartSkinChat),
        (KeyCode::Esc, _) => {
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
