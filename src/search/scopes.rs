#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Name,
    Prompt,
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    pub kind: ScopeKind,
    pub token: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub const SCOPES: [Scope; 3] = [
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
    Scope {
        kind: ScopeKind::Folder,
        token: "@folder",
        label: "folder search",
        hint: "start a new chat in a folder",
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

    #[test]
    fn folder_scope_is_found_and_offered() {
        let scope = find_scope("@Folder").unwrap();
        assert_eq!(scope.kind, ScopeKind::Folder);
        assert_eq!(scope.label, "folder search");
        assert_eq!(scope.hint, "start a new chat in a folder");
        assert_eq!(SCOPES.len(), 3);
        assert!(SCOPES.iter().any(|item| item.kind == ScopeKind::Folder));
    }
}
