#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Name,
    Prompt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub kind: ScopeKind,
    pub token: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub const SCOPES: [Scope; 2] = [
    Scope {
        kind: ScopeKind::Name,
        token: "@name",
        label: "name search",
        hint: "match chat titles and folders",
    },
    Scope {
        kind: ScopeKind::Prompt,
        token: "@prompt",
        label: "prompt search",
        hint: "match words in your prompts",
    },
];

pub fn find_scope(word: &str) -> Option<&'static Scope> {
    let scopes: &'static [Scope] = &SCOPES;
    scopes
        .iter()
        .find(|scope| scope.token.eq_ignore_ascii_case(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_scope_is_whole_word_and_case_insensitive() {
        assert_eq!(
            find_scope("@name").map(|scope| scope.kind),
            Some(ScopeKind::Name)
        );
        assert_eq!(
            find_scope("@PROMPT").map(|scope| scope.kind),
            Some(ScopeKind::Prompt)
        );
        assert!(find_scope("@names").is_none());
        assert!(find_scope("@pro").is_none());
        assert!(find_scope("name").is_none());
        assert!(find_scope("").is_none());
    }
}
