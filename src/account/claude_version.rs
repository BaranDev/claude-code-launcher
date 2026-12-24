use std::sync::Mutex;

use crate::setup::update::{is_newer, parse_version};

pub const OLDEST_CLAUDE: &str = "2.1.335";
static KNOWN_VERSION: Mutex<Option<String>> = Mutex::new(None);

pub fn parse_claude_version(answer: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(answer);
    let version = text.split_whitespace().next()?;
    parse_version(version).map(|_| version.to_string())
}

pub fn is_outdated(version: &str) -> bool {
    is_newer(OLDEST_CLAUDE, version)
}

pub fn remember_version(answer: &[u8]) {
    if let Ok(mut known) = KNOWN_VERSION.lock() {
        *known = parse_claude_version(answer);
    }
}

pub fn is_known_to_be_current() -> bool {
    KNOWN_VERSION.lock().is_ok_and(|known| {
        known
            .as_deref()
            .is_some_and(|version| !is_outdated(version))
    })
}

pub fn update_claude(ask: &dyn Fn(&[&str]) -> Option<String>) -> Result<String, String> {
    let read_current_version = || {
        ask(&["--version"])
            .and_then(|answer| parse_claude_version(answer.as_bytes()))
            .filter(|version| !is_outdated(version))
    };
    if let Some(version) = read_current_version() {
        return Ok(version);
    }
    let answer = ask(&["update"]).unwrap_or_default();
    read_current_version().ok_or(answer)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn update_with(versions: &[&str], answer: &str) -> (Result<String, String>, Vec<String>) {
        let asked = RefCell::new(Vec::new());
        let left = RefCell::new(versions.iter().map(ToString::to_string));
        let end = update_claude(&|args| {
            asked.borrow_mut().push(args.join(" "));
            match args {
                ["--version"] => left.borrow_mut().next(),
                _ => Some(answer.to_string()),
            }
        });
        (end, asked.into_inner())
    }

    #[test]
    fn claude_is_outdated_before_the_version_that_knows_every_hook() {
        assert!(is_outdated("2.1.334"));
        assert!(is_outdated("2.0.900"));
        assert!(!is_outdated("2.1.335"));
        assert!(!is_outdated("2.2.0"));
        assert_eq!(
            parse_claude_version(b"2.1.334 (Claude Code)\n").as_deref(),
            Some("2.1.334")
        );
        assert_eq!(parse_claude_version(b"error: no"), None);
        assert_eq!(parse_claude_version(b""), None);
    }

    #[test]
    fn an_update_ends_with_the_new_version() {
        let (end, asked) = update_with(&["2.1.300", "2.1.358 (Claude Code)"], "done");
        assert_eq!(end, Ok("2.1.358".to_string()));
        assert_eq!(asked, ["--version", "update", "--version"]);
    }

    #[test]
    fn a_claude_that_was_updated_by_hand_is_not_updated_again() {
        let (end, asked) = update_with(&["2.1.358"], "done");
        assert_eq!(end, Ok("2.1.358".to_string()));
        assert_eq!(asked, ["--version"]);
    }

    #[test]
    fn a_failed_update_gives_what_claude_said() {
        let words = "Run winget upgrade Anthropic.ClaudeCode";
        let (end, _) = update_with(&["2.1.300", "2.1.300"], words);
        assert_eq!(end, Err(words.to_string()));
        assert_eq!(update_with(&[], "").0, Err(String::new()));
    }
}
