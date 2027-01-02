use super::sniff::OutputSniffer;

#[test]
fn split_osc_progress_is_returned_once_whole() {
    let mut sniffer = OutputSniffer::new();
    assert!(sniffer.scan(b"\x1b]9;4;3").is_empty());
    assert_eq!(sniffer.scan(b";0\x07"), vec![b"\x1b]9;4;3;0\x07".to_vec()]);
}

#[test]
fn title_with_st_terminator_passes_through() {
    let mut sniffer = OutputSniffer::new();
    assert_eq!(
        sniffer.scan(b"\x1b]0;chat\x1b\\"),
        vec![b"\x1b]0;chat\x1b\\".to_vec()]
    );
}

#[test]
fn win32_and_focus_modes_toggle() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[?9001h\x1b[?1004h");
    assert!(sniffer.modes().win32_input);
    assert!(sniffer.modes().focus);
    sniffer.scan(b"\x1b[?9001l");
    assert!(!sniffer.modes().win32_input);
    assert!(sniffer.modes().focus);
}

#[test]
fn combined_private_modes_are_all_applied() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[?1000;1006h");
    let modes: Vec<u16> = sniffer.modes().mouse_modes.iter().copied().collect();
    assert_eq!(modes, vec![1000, 1006]);
    sniffer.scan(b"\x1b[?1000l");
    let modes: Vec<u16> = sniffer.modes().mouse_modes.iter().copied().collect();
    assert_eq!(modes, vec![1006]);
}

#[test]
fn bracketed_paste_toggles() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[?2004h");
    assert!(sniffer.modes().bracketed_paste);
    sniffer.scan(b"\x1b[?2004l");
    assert!(!sniffer.modes().bracketed_paste);
}

#[test]
fn kitty_push_and_pop_track_a_stack() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[>1u\x1b[>3u");
    assert_eq!(sniffer.modes().kitty_flags, vec![1, 3]);
    sniffer.scan(b"\x1b[<u");
    assert_eq!(sniffer.modes().kitty_flags, vec![1]);
    sniffer.scan(b"\x1b[<5u");
    assert!(sniffer.modes().kitty_flags.is_empty());
}

#[test]
fn kitty_set_replaces_the_top() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[>1u\x1b[=7;1u");
    assert_eq!(sniffer.modes().kitty_flags, vec![7]);
}

#[test]
fn kitty_query_is_not_a_push() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[?u");
    assert!(sniffer.modes().kitty_flags.is_empty());
}

#[test]
fn plain_text_and_other_csi_are_ignored() {
    let mut sniffer = OutputSniffer::new();
    let found = sniffer.scan(b"hello \x1b[31m red \x1b[2J");
    assert!(found.is_empty());
    assert_eq!(sniffer.modes(), &Default::default());
}

#[test]
fn lone_bell_passes_through() {
    let mut sniffer = OutputSniffer::new();
    assert_eq!(sniffer.scan(b"a\x07b"), vec![b"\x07".to_vec()]);
}

#[test]
fn clipboard_and_hyperlink_osc_are_split_correctly() {
    let mut sniffer = OutputSniffer::new();
    let found = sniffer.scan(b"\x1b]52;c;aGk=\x07\x1b]8;;http://x\x07");
    assert_eq!(found, vec![b"\x1b]52;c;aGk=\x07".to_vec()]);
}

#[test]
fn split_csi_across_reads_is_applied() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[?10");
    assert!(!sniffer.modes().focus);
    sniffer.scan(b"04h");
    assert!(sniffer.modes().focus);
}

#[test]
fn oversized_osc_is_dropped_and_scanning_recovers() {
    let mut sniffer = OutputSniffer::new();
    let mut big = b"\x1b]0;".to_vec();
    big.extend(std::iter::repeat_n(b'a', 70_000));
    big.push(7);
    assert!(sniffer.scan(&big).is_empty());
    assert_eq!(
        sniffer.scan(b"\x1b]0;ok\x07"),
        vec![b"\x1b]0;ok\x07".to_vec()]
    );
}

#[test]
fn kitty_set_on_empty_stack_applies_mode() {
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[=1;3u");
    assert_eq!(sniffer.modes().kitty_flags, vec![0]);
    let mut sniffer = OutputSniffer::new();
    sniffer.scan(b"\x1b[=5;1u");
    assert_eq!(sniffer.modes().kitty_flags, vec![5]);
}

#[test]
fn scrollback_clear_passes_through_verbatim() {
    let mut sniffer = OutputSniffer::new();
    assert_eq!(sniffer.scan(b"a\x1b[3Jb"), vec![b"\x1b[3J".to_vec()]);
    assert!(sniffer.scan(b"\x1b[2J\x1b[J\x1b[1J").is_empty());
}

#[test]
fn a_big_copy_is_passed_on() {
    let copy = format!("\x1b]52;c;{}\x07", "QUJD".repeat(200_000));
    assert_eq!(
        OutputSniffer::new().scan(copy.as_bytes()),
        [copy.as_bytes()]
    );
}
