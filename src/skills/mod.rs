pub mod library;
pub mod plugin;
pub mod search_chats;

use std::path::Path;

use crate::skin::skill::{install_skill, remove_skill};
use search_chats::{install_search_skill, remove_search_skill};

pub struct OurSkill {
    pub name: &'static str,
    pub about: &'static str,
    pub install: fn(&Path, &Path) -> Result<(), String>,
    pub remove: fn(&Path) -> Result<(), String>,
}

pub const OUR_SKILLS: [OurSkill; 2] = [
    OurSkill {
        name: "create-ccl-skin",
        about: "Makes a skin for this launcher. Claude asks what you like, then builds it.",
        install: |claude_dir, exe| install_skill(claude_dir, exe).map(|_| ()),
        remove: |claude_dir| remove_skill(claude_dir).map(|_| ()),
    },
    OurSkill {
        name: "search-chats",
        about: "Finds things in your old chats. Ask \"what did we decide about the login page?\" and Claude looks it up.",
        install: install_search_skill,
        remove: remove_search_skill,
    },
];
