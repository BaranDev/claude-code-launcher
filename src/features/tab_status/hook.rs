use std::io::Read;
use std::path::Path;

use serde::Deserialize;

use super::name::find_chat_name;
use crate::app::{find_launcher_dir, uses_new_view};
use crate::features::chat_tabs::report::{TAB_VARIABLE, build_tab_report};
use crate::skin::{TabMarks, read_tab_marks};
use crate::text::{self, clip};
use crate::undo::{run_undo_hook, start_daily_trim};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabState {
    Working,
    YourTurn,
    Approval(String),
    Question,
    Failed,
    Quiet,
    Ended,
}

#[derive(Deserialize)]
struct HookInput {
    hook_event_name: Option<String>,
    tool_name: Option<String>,
    transcript_path: Option<String>,
    cwd: Option<String>,
    prompt: Option<String>,
    session_id: Option<String>,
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
        "SessionEnd" => Some(TabState::Ended),
        _ => None,
    }
}

fn keep_printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !text::is_format_char(*c))
        .collect()
}

fn build_title(head: &[&str], name: &str) -> String {
    let marks: Vec<&str> = head
        .iter()
        .copied()
        .filter(|mark| !mark.is_empty())
        .collect();
    match marks.is_empty() {
        true => name.to_string(),
        false => format!("{} {name}", marks.join(" ")),
    }
}

pub fn build_sequence(state: &TabState, name: &str, marks: &TabMarks) -> String {
    let name = keep_printable(name);
    let separator = marks.separator.as_str();
    let (ring, title) = match state {
        TabState::Working => ("3;0", build_title(&[&marks.working], &name)),
        TabState::YourTurn => ("2;100", build_title(&[&marks.your_turn], &name)),
        TabState::Approval(tool) => (
            "2;100",
            build_title(
                &[&marks.approval, &clip(&keep_printable(tool), 24), separator],
                &name,
            ),
        ),
        TabState::Question => ("2;100", build_title(&[&marks.question, separator], &name)),
        TabState::Failed => ("2;100", build_title(&[&marks.error, separator], &name)),
        TabState::Quiet => ("0;0", name),
        TabState::Ended => ("0;0", String::new()),
    };
    let ring = match marks.progress {
        true => ring,
        false => "0;0",
    };
    format!("\u{1b}]9;4;{ring}\u{7}\u{1b}]2;{title}\u{7}")
}

fn read_hook_input(input: &mut impl Read) -> Option<HookInput> {
    let mut bytes = Vec::new();
    input.take(16 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_undo_copy(launcher_dir: &Path, input: &HookInput) {
    let (Some(event), Some(folder), Some(chat_id)) =
        (&input.hook_event_name, &input.cwd, &input.session_id)
    else {
        return;
    };
    if !uses_new_view(launcher_dir) {
        return;
    }
    run_undo_hook(
        launcher_dir,
        event,
        folder,
        chat_id,
        input.prompt.as_deref(),
    );
    if event == "SessionStart" {
        start_daily_trim(launcher_dir);
    }
}

pub fn run_only_undo_hook(input: &mut impl Read) {
    let (Some(launcher_dir), Some(parsed)) = (find_launcher_dir(), read_hook_input(input)) else {
        return;
    };
    save_undo_copy(&launcher_dir, &parsed);
}

pub fn run_hook(input: &mut impl Read) -> Option<String> {
    let launcher_dir = find_launcher_dir();
    let marks = launcher_dir
        .as_deref()
        .map(read_tab_marks)
        .unwrap_or_default();
    let parsed = read_hook_input(input)?;
    if let Some(launcher_dir) = &launcher_dir {
        save_undo_copy(launcher_dir, &parsed);
    }
    build_hook_answer(parsed, &marks, std::env::var_os(TAB_VARIABLE).is_some())
}

#[cfg(test)]
fn run_hook_with_marks(input: &mut impl Read, marks: &TabMarks) -> Option<String> {
    build_hook_answer(read_hook_input(input)?, marks, false)
}

fn build_hook_answer(parsed: HookInput, marks: &TabMarks, is_in_tab: bool) -> Option<String> {
    let event = parsed.hook_event_name?;
    let state = find_tab_state(&event, parsed.tool_name.as_deref())?;
    let transcript = parsed.transcript_path.as_deref().map(Path::new);
    let name = find_chat_name(transcript, parsed.prompt.as_deref(), parsed.cwd.as_deref());
    let sequence = match is_in_tab {
        true => build_tab_report(&state, &keep_printable(&name)),
        false => build_sequence(&state, &name, marks),
    };
    Some(serde_json::json!({ "terminalSequence": sequence }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::write_tab_marks;
    use std::fs;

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
            ("SessionEnd", None, Some(TabState::Ended)),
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
            (TabState::Ended, "\u{1b}]9;4;0;0\u{7}\u{1b}]2;\u{7}"),
        ];
        for (tab_state, expected) in table {
            assert_eq!(
                build_sequence(&tab_state, "chat", &TabMarks::default()),
                expected
            );
        }
    }

    #[test]
    fn title_strips_control_bytes_and_c1() {
        let hostile = "a\u{1b}]0;x\u{7}b\u{9c}c\nd\u{7f}e\u{85}f\u{2028}g\u{2029}h\u{202e}i\u{200b}j\u{feff}k";
        let sequence = build_sequence(&TabState::YourTurn, hostile, &TabMarks::default());
        assert_eq!(
            sequence,
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! a]0;xbcdefghijk\u{7}"
        );
        let tool = build_sequence(
            &TabState::Approval("Ba\u{1b}sh\u{7}".to_string()),
            "n",
            &TabMarks::default(),
        );
        assert!(tool.ends_with("! approve Bash · n\u{7}"));
        let long = build_sequence(
            &TabState::Approval("t".repeat(30)),
            "n",
            &TabMarks::default(),
        );
        assert!(long.contains(&format!("! approve {}… · n", "t".repeat(23))));
    }

    fn run(stdin: &str) -> Option<String> {
        run_hook_with_marks(&mut stdin.as_bytes(), &TabMarks::default())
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
    fn session_end_output_resets_the_tab_with_allowlisted_sequences() {
        let output = run(r#"{"hook_event_name":"SessionEnd","cwd":"/work/demo"}"#).unwrap();
        let sequence = sequence_of(&output);
        assert_eq!(sequence, "\u{1b}]9;4;0;0\u{7}\u{1b}]2;\u{7}");
        assert_only_allowlisted(&sequence);
    }

    #[test]
    fn unknown_event_and_bad_stdin_print_nothing() {
        assert_eq!(run(r#"{"hook_event_name":"Nope"}"#), None);
        assert_eq!(run("not json"), None);
        assert_eq!(run(""), None);
        assert_eq!(run(r#"{"cwd":"/x"}"#), None);
        assert_eq!(run(r#"{"hook_event_name":5}"#), None);
        assert_eq!(
            run_hook_with_marks(&mut BrokenReader, &TabMarks::default()),
            None
        );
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

    fn all_states() -> [TabState; 7] {
        [
            TabState::Working,
            TabState::YourTurn,
            TabState::Approval("Bash".to_string()),
            TabState::Question,
            TabState::Failed,
            TabState::Quiet,
            TabState::Ended,
        ]
    }

    #[test]
    fn default_marks_match_todays_sequences() {
        let marks = TabMarks::default();
        let expected = [
            "\u{1b}]9;4;3;0\u{7}\u{1b}]2;chat\u{7}",
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! chat\u{7}",
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! approve Bash · chat\u{7}",
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! question · chat\u{7}",
            "\u{1b}]9;4;2;100\u{7}\u{1b}]2;! error · chat\u{7}",
            "\u{1b}]9;4;0;0\u{7}\u{1b}]2;chat\u{7}",
            "\u{1b}]9;4;0;0\u{7}\u{1b}]2;\u{7}",
        ];
        for (tab_state, literal) in all_states().iter().zip(expected) {
            assert_eq!(build_sequence(tab_state, "chat", &marks), literal);
        }
    }

    #[test]
    fn custom_marks_are_used() {
        let marks = TabMarks {
            working: "~".to_string(),
            your_turn: ">>".to_string(),
            approval: "ok?".to_string(),
            question: "?".to_string(),
            error: "X".to_string(),
            separator: "|".to_string(),
            progress: true,
        };
        let title = |tab_state: TabState| build_sequence(&tab_state, "chat", &marks);
        assert!(title(TabState::Working).ends_with("]2;~ chat\u{7}"));
        assert!(title(TabState::YourTurn).ends_with("]2;>> chat\u{7}"));
        assert!(title(TabState::Approval("Bash".to_string())).ends_with("]2;ok? Bash | chat\u{7}"));
        assert!(title(TabState::Question).ends_with("]2;? | chat\u{7}"));
        assert!(title(TabState::Failed).ends_with("]2;X | chat\u{7}"));
    }

    #[test]
    fn progress_off_never_shows_the_ring() {
        let marks = TabMarks {
            progress: false,
            ..TabMarks::default()
        };
        for tab_state in all_states() {
            let on = build_sequence(&tab_state, "chat", &TabMarks::default());
            let off = build_sequence(&tab_state, "chat", &marks);
            assert!(off.starts_with("\u{1b}]9;4;0;0\u{7}"), "{tab_state:?}");
            assert_eq!(
                off.split_once('\u{7}').unwrap().1,
                on.split_once('\u{7}').unwrap().1
            );
        }
    }

    #[test]
    fn hook_falls_back_and_clips_marks() {
        let defaults = TabMarks::default();
        let missing = tempfile::tempdir().unwrap();
        assert_eq!(read_tab_marks(missing.path()), defaults);

        let broken = tempfile::tempdir().unwrap();
        fs::write(broken.path().join("tab-marks.toml"), "your_turn = [").unwrap();
        assert_eq!(read_tab_marks(broken.path()), defaults);

        let big = tempfile::tempdir().unwrap();
        let text = format!("your_turn = \"{}\"\n", "x".repeat(10 * 1024));
        fs::write(big.path().join("tab-marks.toml"), text).unwrap();
        assert_eq!(read_tab_marks(big.path()), defaults);

        let long = tempfile::tempdir().unwrap();
        let text = format!(
            "your_turn = \"{}\"\nerror = \"a\\u001bb\"\n",
            "y".repeat(100)
        );
        fs::write(long.path().join("tab-marks.toml"), text).unwrap();
        let marks = read_tab_marks(long.path());
        assert_eq!(marks.your_turn, format!("{}…", "y".repeat(23)));
        assert_eq!(marks.error, "ab");
        assert_eq!(marks.question, defaults.question);
    }

    #[test]
    fn written_marks_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let marks = TabMarks {
            your_turn: "go".to_string(),
            separator: String::new(),
            progress: false,
            ..TabMarks::default()
        };
        write_tab_marks(dir.path(), &marks).unwrap();
        assert_eq!(read_tab_marks(dir.path()), marks);
    }
}
