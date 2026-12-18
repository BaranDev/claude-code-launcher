use super::SkinIssue;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinEntry {
    pub name: String,
    pub author: String,
    pub builtin: bool,
    pub issues: Vec<SkinIssue>,
}
