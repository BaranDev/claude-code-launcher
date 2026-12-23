use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent};

use super::setup_rows::SetupModel;
use super::{SettingsState, SettingsStep};
use crate::skin::skill::{
    SkillInstall, SkillState, find_skill_dir, has_skill_update, install_skill, read_skill_state,
    replace_skill,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkinQuestion {
    #[default]
    StartChat,
    ReplaceSkill,
    UpdateSkill,
}

fn find_launcher_exe(model: &SetupModel) -> &Path {
    model
        .env
        .current_exe
        .as_deref()
        .unwrap_or(Path::new("claude-launcher"))
}

fn ask(state: &mut SettingsState, prompt: String, question: SkinQuestion) {
    state.message = Some(prompt.clone());
    state.skin_chat_prompt = Some(prompt);
    state.skin_question = question;
}

pub fn start_skin_chat_prompt(state: &mut SettingsState, model: &SetupModel) -> SettingsStep {
    if read_skill_state(&model.env.claude_dir) == SkillState::Theirs {
        let folder = find_skill_dir(&model.env.claude_dir);
        let prompt = format!(
            "{} has a skill that claude-launcher did not write. Replace it? Enter is yes, Esc is no.",
            folder.display()
        );
        ask(state, prompt, SkinQuestion::ReplaceSkill);
        return SettingsStep::Redraw;
    }
    if has_skill_update(&model.env.claude_dir) {
        let prompt = "The skill that makes skins has an update. It replaces the one you have, and in a chat it is called /ccl:create-ccl-skin. Get it? Enter is yes, Esc keeps yours.";
        ask(state, prompt.to_string(), SkinQuestion::UpdateSkill);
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
        Ok((_, outcome)) => offer_chat(state, describe_skill_install(outcome)),
        Err(error) => state.message = Some(error),
    }
    SettingsStep::Redraw
}

fn offer_chat(state: &mut SettingsState, news: &str) {
    let prompt = format!("{news} Start a chat for it now? Enter is yes, Esc is no.");
    ask(state, prompt, SkinQuestion::StartChat);
}

fn describe_skill_install(outcome: SkillInstall) -> &'static str {
    match outcome {
        SkillInstall::Installed => "Claude learned how to make skins.",
        SkillInstall::Updated => "Claude has the newest way to make skins.",
        SkillInstall::Current => "Claude knows how to make skins.",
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
    let question = std::mem::take(&mut state.skin_question);
    match (key.code, question) {
        (KeyCode::Enter, SkinQuestion::ReplaceSkill) => {
            let replaced = replace_skill(&model.env.claude_dir, find_launcher_exe(model));
            Some(offer_skin_chat(state, replaced))
        }
        (KeyCode::Enter, SkinQuestion::UpdateSkill) => {
            let updated = install_skill(&model.env.claude_dir, find_launcher_exe(model));
            Some(offer_skin_chat(state, updated))
        }
        (KeyCode::Enter, SkinQuestion::StartChat) => Some(SettingsStep::StartSkinChat),
        (KeyCode::Esc, SkinQuestion::UpdateSkill) => {
            offer_chat(state, "Your skill stays as it is.");
            Some(SettingsStep::Redraw)
        }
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
