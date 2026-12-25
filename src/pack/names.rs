const TREES: [&str; 5] = ["rules", "skills", "agents", "commands", "output-styles"];

const CLAUDE_FILES: [&str; 5] = [
    "settings.json",
    "CLAUDE.md",
    "keybindings.json",
    "plugins/installed_plugins.json",
    "plugins/known_marketplaces.json",
];

pub(super) const MANIFEST: &str = "manifest.json";
pub(super) const HISTORY: &str = "history.jsonl";
pub(super) const MCP: &str = "mcp-servers.json";
pub(super) const SETTINGS: &str = "claude/settings.json";
pub(super) const GROUPS: &str = "launcher/groups.toml";
pub(super) const SAVED_TABS: &str = "launcher/saved-tabs.toml";

pub(super) fn is_denied_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    let has_denied_ending = [
        ".key", ".pem", ".pfx", ".p12", ".env", ".npmrc", ".netrc", ".pypirc",
    ]
    .iter()
    .any(|ending| lower.ends_with(ending));
    has_denied_ending
        || lower.starts_with(".env")
        || lower.starts_with("id_rsa")
        || lower.starts_with("id_ed25519")
        || lower.contains("secret")
        || lower.contains("password")
        || lower.contains("token")
        || lower.contains("credential")
}

pub(super) fn needs_trust(name: &str) -> bool {
    let Some(inner) = name.strip_prefix("claude/") else {
        return false;
    };
    let is_in_tree = TREES.iter().any(|tree| {
        inner
            .strip_prefix(tree)
            .is_some_and(|rest| rest.starts_with('/'))
    });
    let has_memory = inner
        .split('/')
        .any(|part| part.eq_ignore_ascii_case("memory"));
    is_in_tree || inner == "CLAUDE.md" || has_memory
}

pub(super) fn is_denied_folder(name: &str) -> bool {
    [
        ".git",
        "node_modules",
        "cache",
        ".cache",
        "caches",
        "__pycache__",
    ]
    .iter()
    .any(|denied| name.eq_ignore_ascii_case(denied))
}

fn is_device_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim_end();
    let upper = stem.to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&upper.as_str()) {
        return true;
    }
    let Some(number) = upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
    else {
        return false;
    };
    number.chars().count() == 1 && number.chars().all(|digit| !digit.is_ascii_alphabetic())
}

fn is_safe_part(part: &str) -> bool {
    let has_bad_letter = part
        .chars()
        .any(|letter| letter.is_control() || "\\:<>\"|?*".contains(letter));
    !part.is_empty() && !has_bad_letter && !part.ends_with(['.', ' ']) && !is_device_name(part)
}

pub(super) fn is_safe_name(name: &str) -> bool {
    name.split('/').all(is_safe_part)
}

fn is_chat_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn has_allowed_parts(parts: &[&str]) -> bool {
    let Some((file, folders)) = parts.split_last() else {
        return false;
    };
    !is_denied_file(file) && !folders.iter().any(|folder| is_denied_folder(folder))
}

fn is_project_place(parts: &[&str]) -> bool {
    match parts {
        [_, "memory", _, ..] => true,
        [_, file] => file.strip_suffix(".jsonl").is_some_and(is_chat_id),
        [_, id, _, ..] => is_chat_id(id),
        _ => false,
    }
}

fn is_claude_place(rest: &str) -> bool {
    if CLAUDE_FILES.contains(&rest) {
        return true;
    }
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        ["projects", tail @ ..] => is_project_place(tail) && has_allowed_parts(tail),
        [tree, tail @ ..] => TREES.contains(tree) && has_allowed_parts(tail),
        [] => false,
    }
}

fn is_launcher_place(rest: &str) -> bool {
    if ["settings.toml", "groups.toml", "saved-tabs.toml"].contains(&rest) {
        return true;
    }
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        ["skins", tail @ ..] => has_allowed_parts(tail),
        _ => false,
    }
}

pub(super) fn is_known_place(name: &str) -> bool {
    if !is_safe_name(name) {
        return false;
    }
    if [MANIFEST, HISTORY, MCP].contains(&name) {
        return true;
    }
    match name.split_once('/') {
        Some(("claude", rest)) => is_claude_place(rest),
        Some(("launcher", rest)) => is_launcher_place(rest),
        _ => false,
    }
}

pub(super) fn split_project_name(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("claude/projects/")?.split_once('/')
}

pub(super) fn find_transcript_id(name: &str) -> Option<&str> {
    let (_, rest) = split_project_name(name)?;
    rest.strip_suffix(".jsonl").filter(|id| is_chat_id(id))
}
