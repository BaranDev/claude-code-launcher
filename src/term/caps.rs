#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    TrueColor,
    Palette256,
    Palette16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Detected,
    Env(&'static str),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Caps {
    pub colors: ColorMode,
    pub colors_from: Source,
    pub unicode: bool,
    pub unicode_from: Source,
    pub mouse: bool,
    pub terminal: String,
    pub os: &'static str,
}

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

fn read_text(env: Env, name: &str) -> String {
    env(name).unwrap_or_default()
}

fn forced_colors(env: Env) -> Option<ColorMode> {
    match read_text(env, "CLAUDE_LAUNCHER_COLORS").as_str() {
        "truecolor" => Some(ColorMode::TrueColor),
        "256" => Some(ColorMode::Palette256),
        "16" => Some(ColorMode::Palette16),
        _ => None,
    }
}

fn sniff_colors(env: Env, windows: bool) -> ColorMode {
    let term = read_text(env, "TERM");
    let program = read_text(env, "TERM_PROGRAM");
    let colorterm = read_text(env, "COLORTERM");
    let truecolor_term = ["direct", "kitty", "alacritty", "ghostty"]
        .iter()
        .any(|name| term.contains(name));
    let truecolor_program = ["vscode", "iTerm.app", "WezTerm"].contains(&program.as_str());
    let truecolor_env = colorterm == "truecolor" || colorterm == "24bit";
    if windows || truecolor_env || !read_text(env, "WT_SESSION").is_empty() {
        return ColorMode::TrueColor;
    }
    if truecolor_program || truecolor_term {
        return ColorMode::TrueColor;
    }
    if term.contains("256") {
        return ColorMode::Palette256;
    }
    ColorMode::Palette16
}

fn first_locale(env: Env) -> String {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .map(|name| read_text(env, name))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

fn mentions_utf8(locale: &str) -> bool {
    let lowered = locale.to_ascii_lowercase();
    lowered.contains("utf8") || lowered.contains("utf-8")
}

fn sniff_unicode(env: Env, windows: bool, is_pseudo_console: bool) -> bool {
    if windows {
        return is_pseudo_console
            || !read_text(env, "WT_SESSION").is_empty()
            || !read_text(env, "TERM_PROGRAM").is_empty();
    }
    read_text(env, "TERM") != "linux" && mentions_utf8(&first_locale(env))
}

fn name_terminal(env: Env) -> String {
    let program = read_text(env, "TERM_PROGRAM");
    if !program.is_empty() {
        return program;
    }
    if !read_text(env, "WT_SESSION").is_empty() {
        return "Windows Terminal".to_string();
    }
    let term = read_text(env, "TERM");
    if !term.is_empty() {
        return term;
    }
    "console".to_string()
}

fn name_os(windows: bool) -> &'static str {
    if windows {
        return "Windows";
    }
    match std::env::consts::OS {
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    }
}

pub fn detect_caps(env: Env, windows: bool, is_pseudo_console: bool) -> Caps {
    let forced_mode = forced_colors(env);
    let forced_ascii = read_text(env, "CLAUDE_LAUNCHER_ASCII");
    let forced_ascii_given = !forced_ascii.is_empty();
    Caps {
        colors: forced_mode.unwrap_or_else(|| sniff_colors(env, windows)),
        colors_from: match forced_mode {
            Some(_) => Source::Env("CLAUDE_LAUNCHER_COLORS"),
            None => Source::Detected,
        },
        unicode: if forced_ascii_given {
            forced_ascii == "0"
        } else {
            sniff_unicode(env, windows, is_pseudo_console)
        },
        unicode_from: match forced_ascii_given {
            true => Source::Env("CLAUDE_LAUNCHER_ASCII"),
            false => Source::Detected,
        },
        mouse: read_text(env, "TERM") != "linux",
        terminal: name_terminal(env),
        os: name_os(windows),
    }
}

#[cfg(windows)]
pub fn is_pseudo_console() -> bool {
    use windows_sys::Win32::System::Console::GetConsoleWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let window = unsafe { GetConsoleWindow() };
    if window.is_null() {
        return false;
    }
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    String::from_utf16_lossy(&class[..length.max(0) as usize]) == "PseudoConsoleWindow"
}

#[cfg(not(windows))]
pub fn is_pseudo_console() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn env_override_wins() {
        let caps = detect_caps(&fake_env(&[("CLAUDE_LAUNCHER_COLORS", "16")]), true, false);
        assert_eq!(caps.colors, ColorMode::Palette16);
        assert_eq!(caps.colors_from, Source::Env("CLAUDE_LAUNCHER_COLORS"));
    }

    #[test]
    fn detects_truecolor_sources() {
        let cases: [(&[(&str, &str)], bool); 10] = [
            (&[], true),
            (&[("COLORTERM", "24bit")], false),
            (&[("WT_SESSION", "x")], false),
            (&[("TERM_PROGRAM", "vscode")], false),
            (&[("TERM_PROGRAM", "iTerm.app")], false),
            (&[("TERM_PROGRAM", "WezTerm")], false),
            (&[("TERM", "xterm-kitty")], false),
            (&[("TERM", "alacritty")], false),
            (&[("TERM", "xterm-ghostty")], false),
            (&[("TERM", "xterm-direct")], false),
        ];
        for (pairs, windows) in cases {
            let caps = detect_caps(&fake_env(pairs), windows, false);
            assert_eq!(caps.colors, ColorMode::TrueColor, "{pairs:?}");
            assert_eq!(caps.colors_from, Source::Detected);
        }
    }

    #[test]
    fn falls_back_to_256_then_16() {
        let caps256 = detect_caps(&fake_env(&[("TERM", "xterm-256color")]), false, false);
        assert_eq!(caps256.colors, ColorMode::Palette256);
        let caps16 = detect_caps(&fake_env(&[("TERM", "linux")]), false, false);
        assert_eq!(caps16.colors, ColorMode::Palette16);
    }

    #[test]
    fn detects_unicode() {
        let unicode = |pairs: &[(&str, &str)], windows: bool| {
            detect_caps(&fake_env(pairs), windows, false).unicode
        };
        let unicode_in_pty = |pairs: &[(&str, &str)], windows: bool| {
            detect_caps(&fake_env(pairs), windows, true).unicode
        };
        assert!(unicode(&[("WT_SESSION", "x")], true));
        assert!(!unicode(&[], true));
        assert!(unicode_in_pty(&[], true));
        assert!(!unicode_in_pty(&[("LANG", "C")], false));
        assert!(!unicode_in_pty(&[("CLAUDE_LAUNCHER_ASCII", "1")], true));
        assert!(unicode(&[("LANG", "C.UTF-8"), ("TERM", "xterm")], false));
        assert!(!unicode(&[("LANG", "C")], false));
        assert!(!unicode(
            &[("TERM", "linux"), ("LANG", "en_US.UTF-8")],
            false
        ));
        assert!(!unicode(&[("CLAUDE_LAUNCHER_ASCII", "1")], true));
        assert!(unicode(&[("CLAUDE_LAUNCHER_ASCII", "0")], false));
    }

    #[test]
    fn reports_os_display_name() {
        assert_eq!(detect_caps(&fake_env(&[]), true, false).os, "Windows");
        #[cfg(target_os = "linux")]
        assert_eq!(detect_caps(&fake_env(&[]), false, false).os, "Linux");
        #[cfg(target_os = "macos")]
        assert_eq!(detect_caps(&fake_env(&[]), false, false).os, "macOS");
    }

    #[test]
    fn reports_mouse_and_terminal_name() {
        let linux = detect_caps(&fake_env(&[("TERM", "linux")]), false, false);
        assert!(!linux.mouse);
        assert_eq!(linux.terminal, "linux");
        let windows_terminal = detect_caps(
            &fake_env(&[("WT_SESSION", "x"), ("TERM", "xterm")]),
            true,
            false,
        );
        assert!(windows_terminal.mouse);
        assert_eq!(windows_terminal.terminal, "Windows Terminal");
        let program = detect_caps(
            &fake_env(&[("TERM_PROGRAM", "WezTerm"), ("WT_SESSION", "x")]),
            false,
            false,
        );
        assert_eq!(program.terminal, "WezTerm");
        assert_eq!(
            detect_caps(&fake_env(&[]), false, false).terminal,
            "console"
        );
    }
}
