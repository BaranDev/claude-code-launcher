use super::*;

fn fake_env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }
}

fn find_weak(pairs: &[(&str, &str)], is_windows: bool, is_pseudo: bool) -> Option<WeakTerminal> {
    find_weak_terminal(&fake_env(pairs), is_windows, is_pseudo)
}

fn list_args(command: &Command) -> Vec<String> {
    command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn build_start<'a>(shell: Option<&'a Path>, has_profile: bool) -> Start<'a> {
    Start {
        launcher: Path::new("/it's/claude-launcher"),
        folder: Path::new("/work/my app"),
        shell,
        has_profile,
        script: Path::new("/cache/open-launcher.command"),
    }
}

#[test]
fn editor_terminals_are_found_even_when_the_editor_was_started_from_windows_terminal() {
    let editor = Some(WeakTerminal::Editor);
    assert_eq!(find_weak(&[("TERM_PROGRAM", "vscode")], true, true), editor);
    assert_eq!(
        find_weak(
            &[("TERM_PROGRAM", "vscode"), ("WT_SESSION", "x")],
            true,
            true
        ),
        editor
    );
    assert_eq!(find_weak(&[("TERM_PROGRAM", "zed")], false, false), editor);
    assert_eq!(
        find_weak(&[("TERMINAL_EMULATOR", "JetBrains-JediTerm")], false, false),
        editor
    );
}

#[test]
fn the_old_console_is_only_the_one_with_a_real_console_window() {
    assert_eq!(find_weak(&[], true, false), Some(WeakTerminal::OldConsole));
    assert_eq!(find_weak(&[], true, true), None);
    assert_eq!(find_weak(&[], false, false), None);
    assert_eq!(find_weak(&[("WT_SESSION", "x")], true, false), None);
    assert_eq!(find_weak(&[("ConEmuPID", "7")], true, false), None);
}

#[test]
fn good_terminals_and_remote_shells_are_left_alone() {
    for name in ["WezTerm", "iTerm.app", "ghostty", "tmux", "WarpTerminal"] {
        assert_eq!(find_weak(&[("TERM_PROGRAM", name)], true, false), None);
    }
    for remote in ["SSH_CONNECTION", "WSL_DISTRO_NAME"] {
        let pairs = [("TERM_PROGRAM", "vscode"), (remote, "x")];
        assert_eq!(find_weak(&pairs, false, false), None, "{remote}");
    }
}

#[test]
fn a_better_terminal_must_be_installed() {
    let search_path = std::env::join_paths(["/a", "/b"]).unwrap();
    let found = find_windows_terminal(&search_path, &|path| path == Path::new("/b").join("wt.exe"));
    assert_eq!(found.unwrap().name, "Windows Terminal");
    assert_eq!(find_windows_terminal(&search_path, &|_| false), None);
    let found = find_linux_terminal(&search_path, &|path| path.ends_with("konsole"));
    assert_eq!(found.unwrap().name, "Konsole");
    let found = find_mac_app(&|path| path.ends_with("iTerm.app"));
    assert_eq!(found.unwrap().name, "iTerm");
    let no_screen = find_better_terminal("linux", &fake_env(&[]), &search_path);
    assert_eq!(no_screen, None);
}

#[test]
fn windows_terminal_starts_the_launcher_in_the_same_folder_and_closes_on_ctrl_q() {
    let terminal = BetterTerminal {
        name: "Windows Terminal",
        opener: Opener::WindowsTerminal(PathBuf::from("wt.exe")),
    };
    let shell = Some(Path::new("pwsh.exe"));
    let line = "& '/it''s/claude-launcher'\\; if ($LASTEXITCODE -eq 10) { exit 0 }";
    let plain = build_open_command(&terminal, &build_start(shell, false));
    assert_eq!(
        list_args(&plain),
        [
            "-d",
            "/work/my app",
            "pwsh.exe",
            "-NoLogo",
            "-NoExit",
            "-Command",
            line
        ]
    );
    let with_profile = build_open_command(&terminal, &build_start(shell, true));
    assert_eq!(list_args(&with_profile)[..2], ["-p", "Claude Launcher"]);
    let no_shell = build_open_command(&terminal, &build_start(None, false));
    assert_eq!(list_args(&no_shell)[2..], ["/it's/claude-launcher"]);
}

#[test]
fn the_new_window_does_not_look_like_the_old_one() {
    let terminal = BetterTerminal {
        name: "Konsole",
        opener: Opener::Program(PathBuf::from("konsole"), &["-e"]),
    };
    let command = build_open_command(&terminal, &build_start(None, false));
    assert_eq!(list_args(&command), ["-e", "/it's/claude-launcher"]);
    let removed: Vec<&OsStr> = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        removed,
        ["TERMINAL_EMULATOR", "TERM_PROGRAM", "TERM_PROGRAM_VERSION"]
    );
}

#[test]
fn a_mac_app_opens_a_script_that_quotes_every_path() {
    let terminal = BetterTerminal {
        name: "iTerm",
        opener: Opener::MacApp,
    };
    let start = build_start(None, false);
    let command = build_open_command(&terminal, &start);
    assert_eq!(
        list_args(&command),
        ["-a", "iTerm", "/cache/open-launcher.command"]
    );
    assert_eq!(
        build_mac_script(&start, OsStr::new("/bin")),
        "#!/bin/sh\nexport PATH='/bin'\ncd '/work/my app' || exit 1\nexec '/it'\\''s/claude-launcher'\n"
    );
}
