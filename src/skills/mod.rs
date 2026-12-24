pub mod library;
pub mod plugin;
pub mod search_chats;

use std::path::Path;

use crate::skin::skill::{
    SkillState, find_skill_dir, has_skill_update, install_skill, read_skill_state, remove_skill,
};
use search_chats::{find_search_skill, install_search_skill, remove_search_skill};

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

pub const OUR_SKILLS: [OurSkill; 2] = [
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
        find_state: |claude_dir| match find_search_skill(claude_dir) {
            Some(_) => OurSkillState::Added,
            None => OurSkillState::NotAdded,
        },
        install: install_search_skill,
        remove: remove_search_skill,
    },
];
