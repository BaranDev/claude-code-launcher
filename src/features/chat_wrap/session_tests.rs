use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::time::Duration;

use super::session::{
    build_emergency_restore, build_wrapped_command, is_batch_full, is_wrappable_program,
    should_wrap_chat,
};
use crate::term::ColorMode;

#[test]
fn should_wrap_chat_needs_switch_terminal_and_truecolor() {
    let colors = [ColorMode::TrueColor, ColorMode::Palette256];
    for is_switch_on in [true, false] {
        for is_terminal in [true, false] {
            for mode in colors {
                let expected = is_switch_on && is_terminal && mode == ColorMode::TrueColor;
                assert_eq!(
                    should_wrap_chat(is_switch_on, is_terminal, mode),
                    expected,
                    "switch {is_switch_on} terminal {is_terminal} colors {mode:?}"
                );
            }
        }
    }
}

#[test]
fn only_real_programs_are_wrapped_and_cmd_and_bat_stubs_are_not() {
    assert!(is_wrappable_program(Path::new("C:\\bin\\claude.exe")));
    assert!(is_wrappable_program(Path::new("/usr/bin/claude")));
    assert!(!is_wrappable_program(Path::new("C:\\npm\\claude.cmd")));
    assert!(!is_wrappable_program(Path::new("C:\\npm\\CLAUDE.CMD")));
    assert!(!is_wrappable_program(Path::new("C:\\npm\\claude.bat")));
}

#[test]
fn wrapped_command_matches_plain_command() {
    let args = [OsString::from("--resume"), OsString::from("abc")];
    let dir = Path::new("C:\\work\\chat");
    let command = build_wrapped_command(Path::new("C:\\bin\\claude.exe"), &args, dir, true);
    assert_eq!(
        command.get_argv(),
        &vec![
            OsString::from("C:\\bin\\claude.exe"),
            OsString::from("--resume"),
            OsString::from("abc")
        ]
    );
    assert_eq!(command.get_cwd(), Some(&dir.as_os_str().to_owned()));
    assert_eq!(command.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
    assert_eq!(
        command.get_env("CLAUDE_CODE_DISABLE_TERMINAL_TITLE"),
        Some(OsStr::new("1"))
    );
}

#[test]
fn wrapped_command_without_hooks_keeps_the_title_alone() {
    let command = build_wrapped_command(Path::new("claude"), &[], Path::new("/w"), false);
    assert_eq!(
        command.get_env("CLAUDE_CODE_DISABLE_TERMINAL_TITLE"),
        std::env::var_os("CLAUDE_CODE_DISABLE_TERMINAL_TITLE").as_deref()
    );
    assert_eq!(command.get_env("COLORTERM"), Some(OsStr::new("truecolor")));
}

#[cfg(unix)]
#[test]
fn wrapped_command_sets_pwd_on_unix() {
    let command = build_wrapped_command(Path::new("claude"), &[], Path::new("/w"), false);
    assert_eq!(command.get_env("PWD"), Some(OsStr::new("/w")));
}

#[test]
fn emergency_restore_resets_all_modes() {
    let text = String::from_utf8(build_emergency_restore()).unwrap();
    for sequence in [
        "\x1b[?9001l",
        "\x1b[?1004l",
        "\x1b[?2004l",
        "\x1b[?1000l",
        "\x1b[?1002l",
        "\x1b[?1003l",
        "\x1b[?1005l",
        "\x1b[?1006l",
        "\x1b[?1015l",
        "\x1b[<u",
        "\x1b[?1049l",
        "\x1b[0m",
        "\x1b[?25h",
        "\x1b]111\x1b\\",
    ] {
        assert!(text.contains(sequence), "missing {sequence:?}");
    }
}

#[cfg(windows)]
mod windows_input {
    use super::super::raw_input::decode_utf16;

    #[test]
    fn utf16_units_become_utf8_bytes() {
        let mut pending = None;
        let units: Vec<u16> = "a\u{e7}\u{20ac}".encode_utf16().collect();
        assert_eq!(
            decode_utf16(&units, &mut pending),
            "a\u{e7}\u{20ac}".as_bytes()
        );
    }

    #[test]
    fn a_surrogate_pair_split_across_reads_is_joined() {
        let units: Vec<u16> = "\u{1f600}".encode_utf16().collect();
        let mut pending = None;
        assert!(decode_utf16(&units[..1], &mut pending).is_empty());
        assert_eq!(
            decode_utf16(&units[1..], &mut pending),
            "\u{1f600}".as_bytes()
        );
    }
}

#[test]
fn a_pump_pass_stops_on_size_or_time() {
    assert!(!is_batch_full(1024, Duration::from_millis(1)));
    assert!(is_batch_full(256 * 1024, Duration::ZERO));
    assert!(is_batch_full(10, Duration::from_millis(8)));
}

#[test]
fn a_failing_terminal_write_is_dropped_not_reported() {
    use std::io::Write;

    use super::session::DroppingTerminal;

    let read_only = std::fs::File::open("Cargo.toml").unwrap();
    let mut terminal = DroppingTerminal(read_only);
    assert_eq!(terminal.write(b"\xff\xfe raw").unwrap(), 6);
    terminal.flush().unwrap();
}
