use super::keys::{KeyFilter, MouseReport, Piece, TabCommand};
use super::panes::{HeldPane, place_panes};
use crate::ui::Rect;
use std::thread::sleep;
use std::time::Duration;

fn feed(bytes: &[u8]) -> Vec<Piece> {
    KeyFilter::default().feed(bytes)
}

fn command(command: TabCommand) -> Vec<Piece> {
    vec![Piece::Command(command)]
}

fn pass(bytes: &[u8]) -> Vec<Piece> {
    vec![Piece::Pass(bytes.to_vec())]
}

#[test]
fn alt_and_a_number_work_in_every_form() {
    let forms: [&[u8]; 3] = [b"\x1b2", b"\x1b[50;3u", b"\x1b[50;3;50;1;2;1_"];
    for form in forms {
        assert_eq!(feed(form), command(TabCommand::Show(1)), "{form:?}");
    }
    assert_eq!(feed(b"\x1b0"), command(TabCommand::ShowHome));
}

#[test]
fn altgr_and_a_number_reach_the_chat() {
    let altgr = b"\x1b[50;3;50;1;9;1_";
    assert_eq!(feed(altgr), pass(altgr));
    let number_pad_code = b"\x1b[98;80;0;1;2;1_";
    assert_eq!(feed(number_pad_code), pass(number_pad_code));
    let control_alt = b"\x1b[50;7u";
    assert_eq!(feed(control_alt), pass(control_alt));
}

#[test]
fn the_starter_key_takes_one_more_key() {
    let forms: [&[u8]; 3] = [b"\x1bOQ", b"\x1b[12~", b"\x1b[113;60;0;1;0;1_"];
    for form in forms {
        let mut filter = KeyFilter::default();
        assert_eq!(
            filter.feed(form),
            command(TabCommand::WaitForKey),
            "{form:?}"
        );
        assert!(filter.is_after_starter());
        assert_eq!(filter.feed(b"x"), command(TabCommand::Close));
        assert!(!filter.is_after_starter());
        assert_eq!(filter.feed(b"x"), pass(b"x"));
    }
}

#[test]
fn a_forgotten_menu_lets_the_next_letter_through() {
    let mut filter = KeyFilter::default();
    assert!(!filter.forget_starter());
    filter.feed(b"\x1bOQ");
    assert!(filter.forget_starter());
    assert_eq!(filter.feed(b"x"), pass(b"x"));
}

#[test]
fn every_key_after_the_starter_has_its_command() {
    let table: [(&[u8], TabCommand); 12] = [
        (b"h", TabCommand::ShowHome),
        (b"3", TabCommand::Show(2)),
        (b"n", TabCommand::ShowNextWaiting),
        (b"l", TabCommand::ShowList),
        (b"q", TabCommand::Quit),
        (b"s", TabCommand::ToggleSplit),
        (b"o", TabCommand::FocusNextPane),
        (b"\x1b[D", TabCommand::ShowPrevious),
        (b"\x1b[C", TabCommand::ShowNext),
        (b"\x1bOQ", TabCommand::SendStarterKey),
        (b"c", TabCommand::AnswerSwitch),
        (b"z", TabCommand::Cancel),
    ];
    for (bytes, expected) in table {
        let mut filter = KeyFilter::default();
        filter.feed(b"\x1bOQ");
        assert_eq!(filter.feed(bytes), command(expected), "{bytes:?}");
    }
}

#[test]
fn a_release_of_a_used_key_is_swallowed() {
    let mut filter = KeyFilter::default();
    filter.feed(b"\x1b[113;60;0;1;0;1_");
    assert!(filter.feed(b"\x1b[113;60;0;0;0;1_").is_empty());
    assert!(filter.is_after_starter());
    assert_eq!(
        filter.feed(b"\x1b[72;35;104;1;0;1_"),
        command(TabCommand::ShowHome)
    );
    assert!(filter.feed(b"\x1b[72;35;104;0;0;1_").is_empty());
}

#[test]
fn other_keys_pass_unchanged() {
    let keys: [&[u8]; 7] = [
        b"\x11",
        b"\x0b",
        b"\x04",
        b"\x1b[A",
        b"2",
        "\u{11f}".as_bytes(),
        b"\x1bf",
    ];
    for key in keys {
        assert_eq!(feed(key), pass(key), "{key:?}");
    }
}

#[test]
fn a_sequence_split_in_two_reads_is_still_one_key() {
    let mut filter = KeyFilter::default();
    assert!(filter.feed(b"\x1b[50").is_empty());
    assert_eq!(filter.feed(b";3u"), command(TabCommand::Show(1)));
}

#[test]
fn a_lone_escape_is_released_after_a_moment() {
    let mut filter = KeyFilter::default();
    assert!(filter.feed(b"\x1b").is_empty());
    assert!(filter.release_stale().is_empty());
    std::thread::sleep(std::time::Duration::from_millis(40));
    assert_eq!(filter.release_stale(), pass(b"\x1b"));
}

#[test]
fn pasted_text_never_becomes_a_command() {
    let paste = b"\x1b[200~\x1b2 and \x1bOQ\x1b[201~";
    let pieces = feed(paste);
    let passed: Vec<u8> = pieces
        .iter()
        .flat_map(|piece| match piece {
            Piece::Pass(bytes) => bytes.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(passed, paste);
}

#[test]
fn mouse_reports_are_read_and_written_back() {
    let report = MouseReport {
        button: 0,
        col: 12,
        row: 3,
        is_press: true,
    };
    assert_eq!(feed(b"\x1b[<0;12;3M"), vec![Piece::Mouse(report)]);
    assert_eq!(report.encode(), b"\x1b[<0;12;3M");
}

fn wrap(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| format!("\x1b[0;0;{unit};1;0;1_").into_bytes())
        .collect()
}

#[test]
fn text_wrapped_by_the_windows_console_is_unwrapped() {
    let report = MouseReport {
        button: 0,
        col: 100,
        row: 20,
        is_press: true,
    };
    assert_eq!(feed(&wrap("\x1b[<0;100;20M")), vec![Piece::Mouse(report)]);
    let paste = "\x1b[200~caf\u{e9} \u{1f600} \x1b2\x1b[201~";
    let mut filter = KeyFilter::default();
    let wrapped = wrap(paste);
    let mut passed = Vec::new();
    for part in wrapped.chunks(7) {
        for piece in filter.feed(part) {
            match piece {
                Piece::Pass(bytes) => passed.extend(bytes),
                other => panic!("{other:?}"),
            }
        }
    }
    assert_eq!(String::from_utf8(passed).unwrap(), paste);
    assert_eq!(filter.feed(b"\x1b2"), command(TabCommand::Show(1)));
}

#[test]
fn a_paste_ends_even_when_its_end_mark_arrives_in_two_parts() {
    let mut filter = KeyFilter::default();
    filter.feed(b"\x1b[200~hello\x1b[20");
    sleep(Duration::from_millis(40));
    assert!(filter.release_stale().is_empty());
    assert_eq!(filter.feed(b"1~"), pass(b"\x1b[201~"));
    assert_eq!(filter.feed(b"\x1b2"), command(TabCommand::Show(1)));
}

#[test]
fn a_drag_stays_with_the_pane_it_started_in() {
    let area = Rect {
        x: 0,
        y: 1,
        w: 101,
        h: 20,
    };
    let places = place_panes(2, area);
    let panes = [(7, places[0]), (8, places[1])];
    let report = |button, col, row, is_press| MouseReport {
        button,
        col,
        row,
        is_press,
    };
    let mut held = HeldPane::default();
    let mut follow = |report: MouseReport| {
        held.follow(&panes, report).map(|(id, pane)| {
            let moved = report.move_into(pane);
            (id, moved.col, moved.row)
        })
    };
    assert_eq!(follow(report(0, 60, 5, true)), Some((8, 9, 4)));
    assert_eq!(follow(report(32, 40, 1, true)), Some((8, 1, 1)));
    assert_eq!(follow(report(0, 40, 1, false)), Some((8, 1, 1)));
    assert_eq!(follow(report(0, 40, 1, false)), None);
    assert_eq!(follow(report(0, 51, 5, true)), None);
    assert_eq!(follow(report(35, 10, 5, true)), Some((7, 10, 4)));
    assert_eq!(follow(report(64, 60, 2, true)), Some((8, 9, 1)));
}
