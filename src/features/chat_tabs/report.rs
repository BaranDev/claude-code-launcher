use crate::features::tab_status::hook::TabState;

pub const TAB_VARIABLE: &str = "CLAUDE_LAUNCHER_TAB";
const PREFIX: &str = "ccl-tab|";

fn name_state(state: &TabState) -> &'static str {
    match state {
        TabState::Working => "working",
        TabState::YourTurn => "your_turn",
        TabState::Approval(_) => "approval",
        TabState::Question => "question",
        TabState::Failed => "failed",
        TabState::Quiet => "quiet",
        TabState::Ended => "ended",
    }
}

pub fn build_tab_report(state: &TabState, name: &str) -> String {
    let detail = match state {
        TabState::Approval(tool) => tool.as_str(),
        _ => "",
    };
    let clean: String = format!("{}|{detail}|{name}", name_state(state))
        .chars()
        .filter(|letter| !letter.is_control())
        .collect();
    format!("\u{1b}]2;{PREFIX}{clean}\u{7}")
}

pub fn parse_tab_report(sequence: &[u8]) -> Option<(TabState, String)> {
    let text = std::str::from_utf8(sequence).ok()?;
    let title = text
        .strip_prefix("\u{1b}]2;")
        .or_else(|| text.strip_prefix("\u{1b}]0;"))?;
    let body = title.strip_prefix(PREFIX)?;
    let body = body.trim_end_matches(['\u{7}', '\u{1b}', '\\']);
    let mut parts = body.splitn(3, '|');
    let (word, detail, name) = (parts.next()?, parts.next()?, parts.next()?);
    let state = match word {
        "working" => TabState::Working,
        "your_turn" => TabState::YourTurn,
        "approval" => TabState::Approval(detail.to_string()),
        "question" => TabState::Question,
        "failed" => TabState::Failed,
        "quiet" => TabState::Quiet,
        "ended" => TabState::Ended,
        _ => return None,
    };
    Some((state, name.to_string()))
}

pub fn needs_answer(state: &TabState) -> bool {
    matches!(
        state,
        TabState::Approval(_) | TabState::Question | TabState::Failed
    )
}

pub fn describe_state(state: &TabState) -> &'static str {
    match state {
        TabState::Working => "working",
        TabState::Failed => "stopped with an error",
        _ if needs_answer(state) => "needs your answer",
        _ => "open",
    }
}

pub fn rank_urgency(state: &TabState, is_seen: bool) -> u8 {
    match state {
        _ if needs_answer(state) => 3,
        TabState::Working => 2,
        TabState::YourTurn if !is_seen => 1,
        _ => 0,
    }
}
