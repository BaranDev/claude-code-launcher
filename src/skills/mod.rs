pub mod library;
pub mod plugin;
pub mod text_skill;

use std::path::Path;

use crate::skin::skill::{
    SkillState, find_skill_dir, has_skill_update, install_skill, read_skill_state, remove_skill,
};
use text_skill::TextSkill;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OurSkillState {
    NotAdded,
    HasUpdate,
    Added,
}

pub struct OurSkill {
    pub name: &'static str,
    pub about: &'static str,
    pub find_state: fn(&Path) -> OurSkillState,
    pub install: fn(&Path, &Path) -> Result<(), String>,
    pub remove: fn(&Path) -> Result<(), String>,
}

fn find_text_skill_state(skill: TextSkill, claude_dir: &Path) -> OurSkillState {
    match skill.find(claude_dir) {
        Some(_) => OurSkillState::Added,
        None => OurSkillState::NotAdded,
    }
}

pub const OUR_SKILLS: [OurSkill; 3] = [
    OurSkill {
        name: "create-ccl-skin",
        about: "Makes a skin for this launcher. Claude asks what you like, then builds it.",
        find_state: |claude_dir| match read_skill_state(claude_dir) {
            _ if has_skill_update(claude_dir) => OurSkillState::HasUpdate,
            SkillState::Ours(_) => OurSkillState::Added,
            _ => OurSkillState::NotAdded,
        },
        install: |claude_dir, exe| match read_skill_state(claude_dir) {
            SkillState::Theirs => Err(format!(
                "{} is not ours, so it stays",
                find_skill_dir(claude_dir).display()
            )),
            _ => install_skill(claude_dir, exe).map(|_| ()),
        },
        remove: |claude_dir| remove_skill(claude_dir).map(|_| ()),
    },
    OurSkill {
        name: "search-chats",
        about: "Finds things in your old chats. Ask \"what did we decide about the login page?\" and Claude looks it up.",
        find_state: |claude_dir| find_text_skill_state(TextSkill::SearchChats, claude_dir),
        install: |claude_dir, exe| TextSkill::SearchChats.install(claude_dir, exe),
        remove: |claude_dir| TextSkill::SearchChats.remove(claude_dir),
    },
    OurSkill {
        name: "switch-accounts",
        about: "Switches to another of your Claude accounts when you ask Claude for it.",
        find_state: |claude_dir| find_text_skill_state(TextSkill::SwitchAccounts, claude_dir),
        install: |claude_dir, exe| TextSkill::SwitchAccounts.install(claude_dir, exe),
        remove: |claude_dir| TextSkill::SwitchAccounts.remove(claude_dir),
    },
];
