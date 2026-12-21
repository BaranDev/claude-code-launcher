use super::{SkinIssue, is_builtin_skin_name};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinEntry {
    pub name: String,
    pub author: String,
    pub builtin: bool,
    pub issues: Vec<SkinIssue>,
}

impl SkinEntry {
    pub fn overrides_builtin(&self) -> bool {
        !self.builtin && is_builtin_skin_name(&self.name)
    }
}
