use super::{BUILTIN_SKIN_NAME, SkinIssue};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinEntry {
    pub name: String,
    pub author: String,
    pub builtin: bool,
    pub issues: Vec<SkinIssue>,
}

impl SkinEntry {
    pub fn overrides_builtin(&self) -> bool {
        !self.builtin && self.name == BUILTIN_SKIN_NAME
    }
}
