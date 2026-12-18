use std::io::Read;
use std::path::Path;

use serde::Deserialize;

use super::name::find_chat_name;
use crate::text::clip;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabState {
    Working,
    YourTurn,
    Approval(String),
    Question,
    Failed,
    Quiet,
}

#[derive(Deserialize)]
struct HookInput {
    hook_event_name: Option<String>,
    tool_name: Option<String>,
    transcript_path: Option<String>,
    cwd: Option<String>,
    prompt: Option<String>,
}

pub fn find_tab_state(event: &str, tool_name: Option<&str>) -> Option<TabState> {
    let is_question = tool_name == Some("AskUserQuestion");
    match event {
        "UserPromptSubmit" | "PostToolUse" => Some(TabState::Working),
        "Stop" => Some(TabState::YourTurn),
        "PermissionRequest" if is_question => Some(TabState::Question),
        "PermissionRequest" => Some(TabState::Approval(tool_name.unwrap_or("tool").to_string())),
        "PreToolUse" if is_question => Some(TabState::Question),
        "StopFailure" => Some(TabState::Failed),
        "SessionStart" | "Interrupt" => Some(TabState::Quiet),
        _ => None,
    }
}

fn is_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

fn keep_printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !is_format_char(*c))
        .collect()
}

pub fn build_sequence(state: &TabState, name: &str) -> String {
    let name = keep_printable(name);
    let (ring, title) = match state {
        TabState::Working => ("3;0", name),
        TabState::YourTurn => ("2;100", format!("! {name}")),
        TabState::Approval(tool) => (
            "2;100",
            format!("! approve {} · {name}", clip(&keep_printable(tool), 24)),
        ),
        TabState::Question => ("2;100", format!("! question · {name}")),
        TabState::Failed => ("2;100", format!("! error · {name}")),
        TabState::Quiet => ("0;0", name),
    };
    format!("\u{1b}]9;4;{ring}\u{7}\u{1b}]2;{title}\u{7}")
}

pub fn run_hook(input: &mut impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    input.take(16 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    let parsed: HookInput = serde_json::from_slice(&bytes).ok()?;
    let event = parsed.hook_event_name?;
    let state = find_tab_state(&event, parsed.tool_name.as_deref())?;
    let transcript = parsed.transcript_path.as_deref().map(Path::new);
    let name = find_chat_name(transcript, parsed.prompt.as_deref(), parsed.cwd.as_deref());
    let sequence = build_sequence(&state, &name);
    Some(serde_json::json!({ "terminalSequence": sequence }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(event: &str, tool: Option<&str>) -> Option<TabState> {
        find_tab_state(event, tool)
    }

    #[test]
    fn maps_every_event() {
        let table = [
            ("UserPromptSubmit", None, Some(TabState::Working)),
            ("PostToolUse", Some("Bash"), Some(TabState::Working)),
            ("Stop", None, Some(TabState::YourTurn)),
            (
                "PermissionRequest",
                Some("Bash"),
                Some(TabState::Approval("Bash".to_string())),
            ),
            (
                "PreToolUse",
                Some("AskUserQuestion"),
                Some(TabState::Question),
            ),
            ("PreToolUse", Some("Bash"), None),
            ("StopFailure", None, Some(TabState::Failed)),
            ("SessionStart", None, Some(TabState::Quiet)),
            ("Interrupt", None, Some(TabState::Quiet)),
            ("Notification", None, None),
            ("", None, None),
        ];
        for (event, tool, expected) in table {
            assert_eq!(state(event, tool), expected, "{event} {tool:?}");
        }
    }

    #[test]
    fn ask_user_question_permission_is_a_question() {
        assert_eq!(
            state("PermissionRequest", Some("AskUserQuestion")),
            Some(TabState::Question)
        );
    }

    #[test]
    fn sequences_use_the_right_ring_states() {
        let table = [
            (TabState::Working, "\u{1b}]9;4;3;0\u{7}\u{1b}]2;chat\u{7}"),
            (
                TabState::YourTurn,
                "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! chat\u{7}",
            ),
            (
                TabState::Approval("Bash".to_string()),
                "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! approve Bash · chat\u{7}",
            ),
            (
                TabState::Question,
                "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! question · chat\u{7}",
            ),
            (
                TabState::Failed,
                "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! error · chat\u{7}",
            ),
            (TabState::Quiet, "\u{1b}]9;4;0;0\u{7}\u{1b}]2;chat\u{7}"),
        ];
        for (tab_state, expected) in table {
            assert_eq!(build_sequence(&tab_state, "chat"), expected);
        }
    }

    #[test]
    fn title_strips_control_bytes_and_c1() {
        let hostile = "a\u{1b}]0;x\u{7}b\u{9c}c\nd\u{7f}e\u{85}f\u{2028}g\u{2029}h\u{202e}i\u{200b}j\u{feff}k";
        let sequence = build_sequence(&TabState::YourTurn, hostile);
        assert_eq!(
            sequence,
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! a]0;xbcdefghijk\u{7}"
        );
        let tool = build_sequence(&TabState::Approval("Ba\u{1b}sh\u{7}".to_string()), "n");
        assert!(tool.ends_with("! approve Bash · n\u{7}"));
        let long = build_sequence(&TabState::Approval("t".repeat(30)), "n");
        assert!(long.contains(&format!("! approve {}… · n", "t".repeat(23))));
    }

    fn run(stdin: &str) -> Option<String> {
        run_hook(&mut stdin.as_bytes())
    }

    fn sequence_of(output: &str) -> String {
        let parsed: serde_json::Value = serde_json::from_str(output).unwrap();
        parsed["terminalSequence"].as_str().unwrap().to_string()
    }

    fn assert_only_allowlisted(sequence: &str) {
        let mut rest = sequence;
        while !rest.is_empty() {
            let body = rest.strip_prefix("\u{1b}]").expect("starts with OSC");
            let end = body.find('\u{7}').expect("ends with BEL");
            let payload = &body[..end];
            assert!(
                payload.starts_with("9;4;") || payload.starts_with("2;"),
                "{payload}"
            );
            assert!(!payload.chars().any(|c| c.is_control()), "{payload:?}");
            rest = &body[end + 1..];
        }
    }

    #[test]
    fn output_is_json_with_only_allowlisted_sequences() {
        let input = serde_json::json!({
            "hook_event_name": "Stop",
            "prompt": "hello \u{1b}]52;c;AAAA\u{7} world",
            "cwd": "/work/demo",
        })
        .to_string();
        let output = run(&input).unwrap();
        let sequence = sequence_of(&output);
        assert!(sequence.contains("9;4;2;100"));
        assert!(sequence.contains("! hello ]52;c;AAAA world"));
        assert_only_allowlisted(&sequence);
    }

    #[test]
    fn unknown_event_and_bad_stdin_print_nothing() {
        assert_eq!(run(r#"{"hook_event_name":"Nope"}"#), None);
        assert_eq!(run("not json"), None);
        assert_eq!(run(""), None);
        assert_eq!(run(r#"{"cwd":"/x"}"#), None);
        assert_eq!(run(r#"{"hook_event_name":5}"#), None);
        assert_eq!(run_hook(&mut BrokenReader), None);
    }

    struct BrokenReader;

    impl Read for BrokenReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("broken"))
        }
    }

    #[test]
    fn missing_transcript_falls_back_to_the_folder() {
        let missing = Path::new("/definitely/not/here.jsonl");
        let input = serde_json::json!({
            "hook_event_name": "SessionStart",
            "transcript_path": missing,
            "cwd": "/work/demo",
        })
        .to_string();
        let sequence = sequence_of(&run(&input).unwrap());
        assert_eq!(sequence, "\u{1b}]9;4;0;0\u{7}\u{1b}]2;demo\u{7}");
    }
}
