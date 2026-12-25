use super::background::{explain_blocked_move, is_command_ready};
use super::bar::{BarTab, BarTarget, BarView, find_bar_target, paint_bar};
use super::front::{SINGLE_KEYS, SPLIT_KEYS};
use super::list_box::build_open_list;
use super::panes::{has_room_for, place_panes};
use super::report::{build_tab_report, parse_tab_report, rank_urgency};
use super::sessions::parse_sessions;
use super::split::{find_shown, merge_next, order_bar};
use super::tab::{LiveChat, TabExit};
use crate::features::chat_wrap::look::build_chat_look;
use crate::features::tab_status::hook::TabState;
use crate::skin::{Colors, load_skin};
use crate::term::{ColorMode, Painter};
use crate::ui::Rect;
use std::time::Duration;

const AREA: Rect = Rect {
    x: 0,
    y: 1,
    w: 121,
    h: 39,
};

fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut is_escape = false;
    for letter in text.chars() {
        match (is_escape, letter) {
            (false, '\u{1b}') => is_escape = true,
            (false, other) => out.push(other),
            (true, 'm') => is_escape = false,
            (true, _) => {}
        }
    }
    out
}

fn tab(id: u64, name: &str, state: TabState) -> BarTab {
    BarTab {
        id,
        number: 0,
        name: name.to_string(),
        state,
        is_seen: false,
        has_ended: false,
    }
}

fn view(tabs: Vec<BarTab>, selected: BarTarget) -> BarView {
    let numbered = tabs.into_iter().enumerate().map(|(index, tab)| {
        vec![BarTab {
            number: index + 1,
            ..tab
        }]
    });
    BarView {
        tabs: numbered.collect(),
        selected,
        face: String::new(),
        keys: "F2 menu".to_string(),
    }
}

fn unicode_painter() -> Painter {
    Painter::new(ColorMode::TrueColor, true)
}

#[test]
fn every_state_survives_the_report() {
    let states = [
        TabState::Working,
        TabState::YourTurn,
        TabState::Approval("Bash".to_string()),
        TabState::Question,
        TabState::Failed,
        TabState::Quiet,
        TabState::Ended,
    ];
    for state in states {
        let report = build_tab_report(&state, "fix | login");
        assert_eq!(
            parse_tab_report(report.as_bytes()),
            Some((state.clone(), "fix | login".to_string()))
        );
        assert_eq!(
            parse_tab_report(report.replacen("]2;", "]0;", 1).as_bytes()),
            Some((state, "fix | login".to_string()))
        );
    }
    assert_eq!(parse_tab_report(b"\x1b]2;ccl-tab\x07"), None);
    assert_eq!(parse_tab_report(b"\x1b]2;my title\x07"), None);
}

#[test]
fn a_question_is_more_urgent_than_work_and_work_than_a_finished_chat() {
    let ranks = [
        rank_urgency(&TabState::Question, true),
        rank_urgency(&TabState::Working, true),
        rank_urgency(&TabState::YourTurn, false),
        rank_urgency(&TabState::YourTurn, true),
    ];
    assert!(ranks.windows(2).all(|pair| pair[0] > pair[1]), "{ranks:?}");
}

#[test]
fn the_bar_shows_marks_and_every_name_can_be_clicked() {
    let tabs = vec![
        tab(4, "marketing", TabState::Working),
        tab(9, "fix login", TabState::Question),
    ];
    let bar = paint_bar(
        &view(tabs, BarTarget::Tab(9)),
        100,
        &Colors::default(),
        &unicode_painter(),
    );
    let text = plain(&bar.text);
    assert!(
        text.starts_with(" Home   ● 1 marketing   ? 2 fix login "),
        "{text}"
    );
    assert!(text.trim_end().ends_with(" F2  menu"), "{text}");
    assert_eq!(find_bar_target(&bar.zones, 2), Some(BarTarget::Home));
    let col = text.chars().position(|letter| letter == 'l').unwrap();
    assert!(col > 0);
    assert_eq!(find_bar_target(&bar.zones, 10), Some(BarTarget::Tab(4)));
    assert_eq!(find_bar_target(&bar.zones, 27), Some(BarTarget::Tab(9)));
    let (cells, menu) = bar.zones.last().unwrap();
    assert_eq!((cells.len(), *menu), (9, BarTarget::Key('F')));
    assert_eq!(find_bar_target(&bar.zones, 60), None);
}

#[test]
fn merged_chats_are_one_tab_in_screen_order() {
    let mut merged = view(
        vec![
            tab(4, "fix login", TabState::Quiet),
            tab(9, "checkout", TabState::Working),
            tab(12, "docs", TabState::Quiet),
        ],
        BarTarget::Tab(9),
    );
    let first = merged.tabs.remove(0);
    merged.tabs[0].extend(first);
    let bar = paint_bar(&merged, 100, &Colors::default(), &unicode_painter());
    let text = plain(&bar.text);
    assert!(
        text.starts_with(" Home   2+1 ● checkout │ fix login   3 docs "),
        "{text}"
    );
    assert_eq!(find_bar_target(&bar.zones, 9), Some(BarTarget::Tab(9)));
    assert_eq!(find_bar_target(&bar.zones, 26), Some(BarTarget::Tab(4)));
    assert_eq!(find_bar_target(&bar.zones, 38), Some(BarTarget::Tab(12)));
}

#[test]
fn a_split_grows_then_ends_and_survives_a_look_at_another_chat() {
    let all = [1, 2, 3];
    let roomy = |_: usize| true;
    let pair = merge_next(&all, &[], 2, &roomy);
    assert_eq!(pair, [2, 3]);
    assert_eq!(order_bar(&all, &pair), [vec![1], vec![2, 3]]);
    assert_eq!(order_bar(&all, &[3, 1]), [vec![3, 1], vec![2]]);
    assert_eq!(find_shown(&pair, Some(1)), [1]);
    assert_eq!(find_shown(&pair, Some(3)), [2, 3]);
    assert_eq!(merge_next(&all, &pair, 1, &roomy), [2, 3, 1]);
    let trio = merge_next(&all, &pair, 3, &roomy);
    assert_eq!(trio, [2, 3, 1]);
    assert!(merge_next(&all, &trio, 3, &roomy).is_empty());
    assert!(merge_next(&all, &pair, 3, &|count| count < 3).is_empty());
    assert!(merge_next(&all, &[], 1, &|_| false).is_empty());
    assert!(merge_next(&[1], &[], 1, &roomy).is_empty());
}

#[test]
fn a_narrow_bar_keeps_the_selected_chat() {
    let tabs: Vec<BarTab> = (1..=9)
        .map(|id| tab(id, "a very long chat name", TabState::Quiet))
        .collect();
    for selected in [1, 5, 9] {
        let bar = paint_bar(
            &view(tabs.clone(), BarTarget::Tab(selected)),
            40,
            &Colors::default(),
            &unicode_painter(),
        );
        assert_eq!(crate::text::width(&plain(&bar.text)), 40);
        assert!(
            bar.zones
                .iter()
                .any(|(_, target)| *target == BarTarget::Tab(selected)),
            "{selected}"
        );
    }
}

#[test]
fn the_counter_stays_in_view_next_to_a_split_in_a_narrow_window() {
    let numbered = |id: usize, state| BarTab {
        number: id,
        ..tab(id as u64, "a very long chat name", state)
    };
    let quiet = |id| numbered(id, TabState::Quiet);
    for (merged, width) in [(1, 24), (2, 34), (2, 40), (3, 52)] {
        let bar = paint_bar(
            &BarView {
                tabs: vec![
                    (1..=merged).map(quiet).collect(),
                    vec![numbered(merged + 1, TabState::Question)],
                ],
                ..view(Vec::new(), BarTarget::Tab(1))
            },
            width,
            &Colors::default(),
            &unicode_painter(),
        );
        let text = plain(&bar.text);
        assert!(text.contains("? +1 "), "{merged} {width} {text}");
        assert_eq!(crate::text::width(&text), width);
    }
}

#[test]
fn a_full_bar_counts_the_hidden_chats_and_marks_one_that_waits() {
    let mut tabs: Vec<BarTab> = (1..=12)
        .map(|id| tab(id, "a very long chat name", TabState::Working))
        .collect();
    let paint = |tabs: &[BarTab], selected, width| {
        paint_bar(
            &view(tabs.to_vec(), selected),
            width,
            &Colors::default(),
            &unicode_painter(),
        )
    };
    for width in [40, 60, 80, 120, 160] {
        for selected in [BarTarget::Home, BarTarget::Tab(1), BarTarget::Tab(7)] {
            let bar = paint(&tabs, selected, width);
            let text = plain(&bar.text);
            let count = |wanted: fn(&BarTarget) -> bool| {
                bar.zones
                    .iter()
                    .filter(|(_, target)| wanted(target))
                    .count()
            };
            let shown = count(|target| matches!(target, BarTarget::Tab(_)));
            assert!(
                text.contains(&format!(" +{} ", 12 - shown)),
                "{width} {text}"
            );
            assert_eq!(count(|target| *target == BarTarget::Hidden), 1, "{text}");
            assert!(text.trim_end().ends_with(" F2  menu"), "{width} {text}");
        }
    }
    assert!(!plain(&paint(&tabs, BarTarget::Home, 80).text).contains("? +"));
    tabs[1].state = TabState::Question;
    tabs[2].state = TabState::YourTurn;
    assert!(plain(&paint(&tabs, BarTarget::Home, 80).text).contains("? +"));
    let roomy = paint(&tabs[..3], BarTarget::Home, 160);
    assert!(!plain(&roomy.text).contains(" +"));
}

#[test]
fn the_keys_fit_a_normal_window_even_when_the_face_does_not() {
    let tabs: Vec<BarTab> = (1..=12)
        .map(|id| tab(id, "fix login page", TabState::Working))
        .collect();
    for keys in [SINGLE_KEYS, SPLIT_KEYS] {
        let paint = |width| {
            let view = BarView {
                face: "( o.o )".to_string(),
                keys: keys.to_string(),
                ..view(tabs.clone(), BarTarget::Tab(12))
            };
            plain(&paint_bar(&view, width, &Colors::default(), &unicode_painter()).text)
        };
        let normal = paint(120);
        assert!(normal.trim_end().ends_with(" Q  quit"), "{normal}");
        assert!(normal.contains(" +11 "), "{normal}");
        assert!(!normal.contains("o.o"), "{normal}");
        assert!(!normal.contains(" A  save"), "{normal}");
        let wide = paint(160);
        assert!(wide.contains("o.o") && wide.trim_end().ends_with(" Q  quit"));
        assert!(wide.contains(" A  save"), "{wide}");
    }
}

#[test]
fn the_open_list_names_every_chat_and_what_it_does() {
    let mut tabs = view(
        vec![
            tab(4, "fix login", TabState::Question),
            tab(9, "docs", TabState::YourTurn),
            tab(12, "checkout", TabState::Working),
        ],
        BarTarget::Home,
    )
    .tabs
    .concat();
    tabs[2].has_ended = true;
    let shown: Vec<(String, String)> = build_open_list(&tabs)
        .entries
        .into_iter()
        .map(|entry| (entry.label, entry.note))
        .collect();
    let wanted = [
        ("1 fix login", "needs your answer"),
        ("2 docs", "done"),
        ("3 checkout", "ended"),
    ];
    assert_eq!(
        shown,
        wanted.map(|(label, note)| (label.to_string(), note.to_string()))
    );
}

#[test]
fn panes_never_overlap_and_stay_inside() {
    for count in 1..=4 {
        let panes = place_panes(count, AREA);
        assert_eq!(panes.len(), count);
        for row in AREA.y..AREA.y + AREA.h {
            for col in 0..AREA.w {
                let owners = panes.iter().filter(|pane| pane.contains(col, row)).count();
                assert!(owners <= 1, "{count} {col} {row}");
            }
        }
        assert!(
            panes
                .iter()
                .all(|pane| pane.x + pane.w <= AREA.w && pane.y + pane.h <= AREA.y + AREA.h)
        );
    }
    assert!(has_room_for(4, AREA));
    assert!(!has_room_for(2, Rect { w: 70, ..AREA }));
}

#[test]
fn an_error_or_a_very_short_run_keeps_its_last_screen() {
    let exit = |code, seconds| TabExit {
        code,
        ran_for: Duration::from_secs(seconds),
    };
    assert!(exit(1, 60).should_keep_screen());
    assert!(exit(0, 2).should_keep_screen());
    assert!(!exit(0, 60).should_keep_screen());
}

#[test]
fn a_live_chat_sorts_its_reports_bells_and_clipboard() {
    let look = build_chat_look(&load_skin("synthwave", std::path::Path::new("")).0);
    let mut live = LiveChat::new(40, 10, &look);
    let report = build_tab_report(&TabState::Working, "docs");
    live.absorb(format!("hi{report}\u{7}\u{1b}]52;c;aGk=\u{7}").as_bytes());
    assert_eq!(live.state, TabState::Working);
    assert!(live.has_messages);
    assert_eq!(live.signals, b"\x07");
    assert_eq!(live.clipboard, b"\x1b]52;c;aGk=\x07");
    assert!(live.absorb(b"\x1b[c").starts_with(b"\x1b["));
}

fn screen(rows: &[&str]) -> Vec<String> {
    rows.iter().map(ToString::to_string).collect()
}

#[test]
fn enter_is_pressed_only_when_the_command_stands_alone() {
    let suggestion = "  ❯ /background (bg)     Send this session to the background";
    assert!(is_command_ready(&screen(&[
        suggestion,
        "────",
        "❯ /bg",
        "────"
    ])));
    assert!(!is_command_ready(&screen(&["────", "❯ /bg", "────"])));
    assert!(!is_command_ready(&screen(&[
        suggestion,
        "❯ half written/bg"
    ])));
    assert!(!is_command_ready(&screen(&[
        "Do you want to proceed?",
        "❯ 1. Yes"
    ])));
}

#[test]
fn a_chat_moves_only_when_claude_says_it_can() {
    let sessions = parse_sessions(
        br#"[{"pid":7,"sessionId":"a","status":"busy"},{"pid":8,"sessionId":"b","status":"waiting"},{"sessionId":"c","id":"4236558c","status":"idle"}]"#,
    )
    .unwrap();
    assert_eq!(explain_blocked_move(Some(7), Some(&sessions)), None);
    assert_eq!(
        explain_blocked_move(Some(8), Some(&sessions)),
        Some("it is waiting for your answer")
    );
    assert!(explain_blocked_move(Some(9), Some(&sessions)).is_some());
    assert!(explain_blocked_move(None, Some(&sessions)).is_some());
    assert!(explain_blocked_move(Some(7), None).is_some());
    assert_eq!(sessions[2].background_id.as_deref(), Some("4236558c"));
}
