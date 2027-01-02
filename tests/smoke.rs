#![cfg(unix)]

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use portable_pty::{Child, CommandBuilder, PtySize, native_pty_system};
use tempfile::TempDir;

const SESSION_ID: &str = "11111111-2222-3333-4444-555555555555";
const NEW_SESSION_ID: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const OLDER_SESSION_ID: &str = "66666666-7777-8888-9999-000000000000";
const RUN_TIMEOUT: Duration = Duration::from_secs(20);
const STUB_DONE: &str = "claude-stub-done";
const MARKER_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
enum Wait {
    Secs(f32),
    Text(&'static str),
    Returned,
}

type Steps<'a> = &'a [(Wait, &'a [u8])];
type Env<'a> = &'a [(&'a str, &'a str)];

struct Fixture {
    _guard: TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let guard = tempfile::tempdir().unwrap();
        let root = guard.path().canonicalize().unwrap();
        let fixture = Fixture {
            _guard: guard,
            root,
        };
        fixture.write_chat();
        fixture.write_tab_status_off();
        fixture.write_claude_settings(r#"{"cleanupPeriodDays": 3650}"#);
        fixture.write_stub_claude();
        fixture
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn project(&self) -> PathBuf {
        self.root.join("proj")
    }

    fn older_project(&self) -> PathBuf {
        self.root.join("older proj")
    }

    fn result_path(&self) -> PathBuf {
        self.root.join("result")
    }

    fn write_chat(&self) {
        let claude = self.home().join(".claude");
        fs::create_dir_all(self.project().join("inner")).unwrap();
        fs::create_dir_all(self.older_project()).unwrap();
        fs::create_dir_all(claude.join("projects/proj")).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let prompts = ["fix the login bug", "add tests for it"];
        let chats = [
            (OLDER_SESSION_ID, self.older_project(), 120_000),
            (SESSION_ID, self.project(), 60_000),
        ];
        let history: String = chats
            .iter()
            .flat_map(|(session, project, age)| {
                prompts.iter().enumerate().map(move |(index, prompt)| {
                    let entry = serde_json::json!({
                        "display": prompt,
                        "project": project.to_str().unwrap(),
                        "timestamp": now - age + index as u64,
                        "sessionId": session,
                    });
                    format!("{entry}\n")
                })
            })
            .collect();
        fs::write(claude.join("history.jsonl"), history).unwrap();
        let transcript = serde_json::json!({"customTitle": "Demo Chat", "gitBranch": "main"});
        fs::write(
            claude.join(format!("projects/proj/{SESSION_ID}.jsonl")),
            format!("{transcript}\n"),
        )
        .unwrap();
        fs::create_dir_all(claude.join("projects/older")).unwrap();
        let older = serde_json::json!({"customTitle": "Older Chat"});
        fs::write(
            claude.join(format!("projects/older/{OLDER_SESSION_ID}.jsonl")),
            format!("{older}\n"),
        )
        .unwrap();
    }

    fn write_tab_status_off(&self) {
        self.write_tab_status("false");
    }

    fn write_tab_status(&self, value: &str) {
        self.write_settings(&format!("tab_status = {value}\nwelcome_done = true\n"));
    }

    fn write_settings(&self, text: &str) {
        let launcher = self.home().join(".claude/launcher");
        fs::create_dir_all(&launcher).unwrap();
        let version = env!("CARGO_PKG_VERSION");
        let view = match text.contains("new_view") {
            true => "",
            false => "new_view = false\n",
        };
        let text =
            format!("{text}{view}manager_intro_done = true\nlast_run_version = \"{version}\"\n");
        fs::write(launcher.join("settings.toml"), text).unwrap();
    }

    fn write_claude_settings(&self, text: &str) {
        fs::write(self.home().join(".claude/settings.json"), text).unwrap();
    }

    fn write_account_answers(&self, status: &str, usage: &str) {
        fs::write(self.root.join("auth_status"), status).unwrap();
        fs::write(self.root.join("usage"), usage).unwrap();
    }

    fn require_welcome(&self) {
        self.write_settings("tab_status = false\n");
    }

    fn env_result_path(&self) -> PathBuf {
        self.root.join("env_result")
    }

    fn write_claude_versions(&self, now: &str, after_update: &str, update_answer: &str) {
        for (name, text) in [
            ("version", now),
            ("next_version", after_update),
            ("update_answer", update_answer),
        ] {
            fs::write(self.root.join(name), format!("{text}\n")).unwrap();
        }
    }

    fn write_stub_claude(&self) {
        self.write_claude_versions("2.1.355 (Claude Code)", "2.1.355 (Claude Code)", "");
        self.write_account_answers(r#"{"loggedIn":true,"apiProvider":"firstParty"}"#, "{}");
        self.write_stub_claude_running("");
    }

    fn write_stub_claude_running(&self, extra: &str) {
        let bin = self.root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) cat {root}/version; exit 0;;\nupdate) cat {root}/update_answer; cp {root}/next_version {root}/version; exit 0;;\nauth) cat {root}/auth_status; exit 0;;\n-p) cat {root}/usage; exit 0;;\nagents) cat {root}/sessions 2>/dev/null || echo '[]'; exit 0;;\nstop) echo \"$2\" > {root}/stopped; exit 0;;\nesac\necho \"args=$* pwd=$(pwd)\" > {}\necho \"title_off=$CLAUDE_CODE_DISABLE_TERMINAL_TITLE\" > {}\n{extra}\necho {STUB_DONE}\nexit ${{CLAUDE_STUB_EXIT:-0}}\n",
            self.result_path().display(),
            self.env_result_path().display(),
            root = self.root.display()
        );
        let stub = bin.join("claude");
        fs::write(&stub, script).unwrap();
        make_executable(&stub);
    }

    fn write_skin(&self, name: &str, skin_toml: &str) {
        let skin_dir = self.home().join(".claude/launcher/skins").join(name);
        fs::create_dir_all(&skin_dir).unwrap();
        fs::write(skin_dir.join("skin.toml"), skin_toml).unwrap();
    }

    fn build_command(&self, env: Env) -> CommandBuilder {
        let binary_dir = Path::new(env!("CARGO_BIN_EXE_claude-launcher"))
            .parent()
            .unwrap()
            .display()
            .to_string();
        let search_path = [
            self.root.join("bin").display().to_string(),
            binary_dir,
            "/usr/bin".to_string(),
            "/bin".to_string(),
        ]
        .join(":");
        let mut command = CommandBuilder::new("bash");
        command.args(["-c", "claude-launcher; echo \"STATUS=$?\""]);
        command.env_clear();
        command.env("HOME", self.home());
        command.env("PATH", search_path);
        command.env("TERM", "xterm-256color");
        command.env("LANG", "C.UTF-8");
        command.env("COLORTERM", "truecolor");
        command.env("CLAUDE_LAUNCHER_NAME", "Tester");
        for (key, value) in env {
            command.env(key, value);
        }
        command.cwd(&self.root);
        command
    }

    fn run(&self, steps: Steps, env: Env) -> (String, Option<String>) {
        let (text, result) = self.run_with_colors(steps, env);
        (remove_colors(&text), result)
    }

    fn run_with_colors(&self, steps: Steps, env: Env) -> (String, Option<String>) {
        let _ = fs::remove_file(self.result_path());
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 40,
                cols: 200,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut child = pair.slave.spawn_command(self.build_command(env)).unwrap();
        drop(pair.slave);
        let mut writer = pair.master.take_writer().unwrap();
        let chunks = start_reading(pair.master.try_clone_reader().unwrap());
        let mut output = Vec::new();
        for (wait, data) in steps {
            wait_for(*wait, &chunks, &mut output, child.as_mut());
            let sent = writer.write_all(data).and_then(|()| writer.flush());
            if let Err(error) = sent {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "could not write to the launcher ({error}); last output: {}",
                    describe_tail(&output)
                );
            }
        }
        collect_output(&chunks, &mut output, Duration::from_secs(3));
        let deadline = Instant::now() + RUN_TIMEOUT;
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "launcher still running after {RUN_TIMEOUT:?}; last output: {}",
                    describe_tail(&output)
                );
            }
            collect_output(&chunks, &mut output, Duration::from_millis(50));
        }
        collect_output(&chunks, &mut output, Duration::from_millis(500));
        drop(writer);
        drop(pair.master);
        let result = fs::read_to_string(self.result_path())
            .ok()
            .map(|text| text.trim().to_string());
        (String::from_utf8_lossy(&output).into_owned(), result)
    }
}

fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn start_reading(mut reader: Box<dyn Read + Send>) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0u8; 65536];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 || sender.send(buffer[..count].to_vec()).is_err() {
                return;
            }
        }
    });
    receiver
}

fn wait_for(wait: Wait, chunks: &Receiver<Vec<u8>>, output: &mut Vec<u8>, child: &mut dyn Child) {
    let (marker, after) = match wait {
        Wait::Secs(seconds) => {
            collect_output(chunks, output, Duration::from_secs_f32(seconds));
            return;
        }
        Wait::Text(marker) => (marker, None),
        Wait::Returned => ("RECENT CHATS", Some(STUB_DONE)),
    };
    let deadline = Instant::now() + MARKER_TIMEOUT;
    while !is_drawn_after(&String::from_utf8_lossy(output), marker, after) {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "launcher never drew {marker:?}; last output: {}",
                describe_tail(output)
            );
        }
        collect_output(chunks, output, Duration::from_millis(50));
    }
    collect_output(chunks, output, Duration::from_millis(300));
}

fn is_drawn_after(text: &str, marker: &str, after: Option<&str>) -> bool {
    let drawn = squeeze(text);
    let Some(anchor) = after else {
        return drawn.contains(&squeeze(marker));
    };
    drawn
        .rfind(anchor)
        .is_some_and(|start| drawn[start..].contains(&squeeze(marker)))
}

fn squeeze(text: &str) -> String {
    strip_escapes(text).split_whitespace().collect()
}

fn is_shown(text: &str, words: &str) -> bool {
    is_drawn_after(text, words, None)
}

fn collect_output(chunks: &Receiver<Vec<u8>>, output: &mut Vec<u8>, duration: Duration) {
    let deadline = Instant::now() + duration;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match chunks.recv_timeout(remaining) {
            Ok(chunk) => output.extend(chunk),
            Err(RecvTimeoutError::Timeout) => return,
            Err(RecvTimeoutError::Disconnected) => {
                thread::sleep(remaining);
                return;
            }
        }
    }
}

fn run(steps: Steps, env: Env) -> (String, Option<String>) {
    Fixture::new().run(steps, env)
}

const KEY_X: &[u8] = b"x";
const ENTER: &[u8] = b"\r";
const ESC: &[u8] = b"\x1b";
const CTRL_A: &[u8] = b"\x01";
const CTRL_K: &[u8] = b"\x0b";
const CTRL_O: &[u8] = b"\x0f";
const CTRL_R: &[u8] = b"\x12";
const DOWN_ENTER: &[u8] = b"\x1b[B\r";
const INTRO_KEY: (Wait, &[u8]) = (Wait::Text("press any key"), KEY_X);
const BACK_AND_LEAVE: (Wait, &[u8]) = (Wait::Returned, ESC);
const PICKER_DRAWN: Wait = Wait::Text("RECENT CHATS");
const MANAGER_DRAWN: Wait = Wait::Text("Your chats");
const STATUS_DRAWN: Wait = Wait::Text("Platform");
const SETTINGS_DRAWN: Wait = Wait::Text("Changes are saved right away");

#[test]
fn intro_is_drawn() {
    let (text, _) = run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(is_shown(&text, "press any key"));
}

#[test]
fn greeting_uses_the_configured_name() {
    let (text, _) = run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(is_shown(&text, "Tester"));
}

#[test]
fn chat_list_is_shown() {
    let (text, _) = run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(is_shown(&text, "RECENT CHATS"));
    assert!(text.contains("\x1b]2;Claude Launcher\x07"));
}

#[test]
fn claude_config_dir_moves_the_claude_folder() {
    let fixture = Fixture::new();
    let moved = fixture.root.join("elsewhere");
    fs::rename(fixture.home().join(".claude"), &moved).unwrap();
    let (text, _) = fixture.run(
        &[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE],
        &[("CLAUDE_CONFIG_DIR", moved.to_str().unwrap())],
    );
    assert!(
        is_shown(&text, "Demo Chat"),
        "{}",
        describe_tail(text.as_bytes())
    );
}

fn add_second_account(fixture: &Fixture) -> PathBuf {
    let work = fixture.root.join("work account");
    fs::create_dir_all(work.join("launcher")).unwrap();
    let first = fixture.home().join(".claude/launcher");
    fs::copy(
        first.join("settings.toml"),
        work.join("launcher/settings.toml"),
    )
    .unwrap();
    let accounts = format!("own_setup = [{work:?}]\n[[others]]\nname = \"Work\"\ndir = {work:?}\n");
    fs::write(first.join("profiles.toml"), accounts).unwrap();
    fs::copy(
        fixture.home().join(".claude/settings.json"),
        work.join("settings.json"),
    )
    .unwrap();
    work
}

#[test]
fn a_shell_of_a_second_account_opens_that_account() {
    let fixture = Fixture::new();
    let work = add_second_account(&fixture);
    let (text, _) = fixture.run(
        &[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE],
        &[("CLAUDE_CONFIG_DIR", work.to_str().unwrap())],
    );
    assert!(
        is_shown(&text, "Tester (Work)"),
        "{}",
        describe_tail(text.as_bytes())
    );
}

#[test]
fn a_transfer_opened_in_a_second_account_keeps_the_groups() {
    let fixture = Fixture::new();
    let first = fixture.home().join(".claude/launcher/groups.toml");
    fs::write(
        &first,
        "[[groups]]\nid = \"g1\"\nname = \"Shop\"\nmembers = [\"a\"]\n",
    )
    .unwrap();
    let work = add_second_account(&fixture);
    let pack = fixture.root.join("setup.cclpack");
    let transfer = |action: &str, account: Option<&Path>| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_claude-launcher"));
        command.args([action, pack.to_str().unwrap()]);
        command.env("HOME", fixture.home());
        command.env("PATH", fixture.root.join("bin"));
        command.env_remove("CLAUDE_CONFIG_DIR");
        command.envs(account.map(|dir| ("CLAUDE_CONFIG_DIR", dir)));
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    transfer("pack", None);
    fs::write(
        &first,
        "[[groups]]\nid = \"g2\"\nname = \"Mine\"\nmembers = [\"b\"]\n",
    )
    .unwrap();
    transfer("unpack", Some(&work));
    let groups = fs::read_to_string(&first).unwrap();
    assert!(
        groups.contains("Shop") && groups.contains("Mine"),
        "{groups}"
    );
    assert!(!work.join("launcher/groups.toml").exists());
}

#[test]
fn details_pane_is_rendered() {
    let (text, _) = run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(text.contains('◢'));
}

#[test]
fn enter_resumes_in_the_chat_folder() {
    let fixture = Fixture::new();
    let (_, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    let expected = format!(
        "args=--resume {SESSION_ID} pwd={}",
        fixture.project().display()
    );
    assert_eq!(result, Some(expected));
}

#[test]
fn click_skips_the_intro_and_a_typed_folder_starts_a_new_chat() {
    let (_, result) = run(
        &[
            (Wait::Text("press any key"), b"\x1b[<0;10;10M\x1b[<0;10;10m"),
            (PICKER_DRAWN, b"/tmp"),
            (Wait::Secs(0.6), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    assert_eq!(result.as_deref(), Some("args= pwd=/tmp"));
}

#[test]
fn claude_exit_returns_to_the_picker() {
    let (text, _) = run(
        &[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE],
        &[("CLAUDE_STUB_EXIT", "7")],
    );
    assert!(text.contains("STATUS=0"));
    assert!(!is_shown(
        &text[text.rfind(STUB_DONE).unwrap()..],
        "press any key"
    ));
}

#[test]
fn missing_claude_prints_a_hint() {
    let fixture = Fixture::new();
    fs::remove_file(fixture.root.join("bin/claude")).unwrap();
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER)], &[]);
    assert!(is_shown(&text, "claude was not found on PATH"));
    assert!(text.contains("STATUS=127"));
    assert_eq!(result, None);
}

#[test]
fn esc_leaves_without_starting_claude() {
    let fixture = Fixture::new();
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &[]);
    assert!(result.is_none());
    assert!(text.contains("STATUS=0"));
}

#[test]
fn plain_terminal_gets_16_colors_and_ascii() {
    let (text, result) = Fixture::new().run_with_colors(
        &[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE],
        &[
            ("TERM", "linux"),
            ("LANG", "C"),
            ("COLORTERM", ""),
            ("WT_SESSION", ""),
            ("TERM_PROGRAM", ""),
        ],
    );
    assert!(!text.contains("\x1b[38;2;"));
    assert!(!text.contains('\u{2580}'));
    assert!(is_shown(&text, "RECENT CHATS"));
    assert!(result.is_some());
}

#[test]
fn ctrl_a_turns_animations_off() {
    let (text, result) = run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, CTRL_A),
            (Wait::Secs(1.5), CTRL_K),
            (Wait::Secs(1.5), ESC),
            (Wait::Secs(1.5), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    assert!(is_shown(&text, "animations off"));
    assert!(result.is_some());
}

#[test]
fn animations_off_skips_the_intro_and_outro() {
    let fixture = Fixture::new();
    fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, CTRL_A),
            (Wait::Secs(1.5), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    let (text, result) = fixture.run(&[(PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(!is_shown(&text, "press any key"));
    assert!(!is_shown(&text, "resuming"));
    assert!(result.is_some());
}

#[test]
fn ctrl_o_toggles_animations_and_it_persists() {
    let fixture = Fixture::new();
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, CTRL_O),
            (SETTINGS_DRAWN, DOWN_ENTER),
            (Wait::Secs(1.0), ESC),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    assert!(is_shown(&text, "Settings"));
    let settings =
        fs::read_to_string(fixture.home().join(".claude/launcher/settings.toml")).unwrap();
    assert!(settings.contains("animations = false"), "{settings}");
    let (text, result) = fixture.run(&[(PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(!is_shown(&text, "press any key"));
    assert!(result.is_some());
}

#[test]
fn ctrl_o_in_status_opens_settings() {
    let fixture = Fixture::new();
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b"\x1bOP"),
            (Wait::Secs(1.0), CTRL_O),
            (Wait::Secs(1.0), DOWN_ENTER),
            (Wait::Secs(1.0), ESC),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    assert!(text.rfind("Changes are saved").unwrap() > text.rfind("Platform").unwrap());
    let settings =
        fs::read_to_string(fixture.home().join(".claude/launcher/settings.toml")).unwrap();
    assert!(settings.contains("animations = false"), "{settings}");
}

#[test]
fn ctrl_r_renames_and_the_title_survives_a_restart() {
    let fixture = Fixture::new();
    let (text, result) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, CTRL_R),
            (Wait::Secs(1.0), b"Zeta"),
            (Wait::Secs(1.0), ENTER),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    assert!(is_shown(&text, "RENAME"));
    assert_eq!(result, None);
    let transcript = fixture
        .home()
        .join(format!(".claude/projects/proj/{SESSION_ID}.jsonl"));
    let written = fs::read_to_string(transcript).unwrap();
    assert!(
        written.contains("\"customTitle\":\"Demo ChatZeta\""),
        "{written}"
    );
    assert!(
        written.contains("\"agentName\":\"Demo ChatZeta\""),
        "{written}"
    );
    let (text, _) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &[]);
    assert!(is_shown(&text, "Demo ChatZeta"));
}

#[test]
fn ctrl_c_leaves_like_esc() {
    let fixture = Fixture::new();
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, b"\x03")], &[]);
    assert!(result.is_none());
    assert!(text.contains("STATUS=0"));
    let last_hide = text.rfind("\x1b[?25l");
    let last_show = text.rfind("\x1b[?25h");
    assert!(last_show.is_some());
    assert!(last_show > last_hide);
}

#[test]
fn ctrl_q_exits_with_10() {
    let fixture = Fixture::new();
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, b"\x11")], &[]);
    assert!(result.is_none());
    assert!(text.contains("STATUS=10"));
}

#[test]
fn prompt_scope_finds_old_prompt() {
    let (_, result) = run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b" @prompt login bug"),
            (Wait::Secs(1.0), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    let resumed = result.unwrap_or_default();
    assert!(resumed.starts_with(&format!("args=--resume {SESSION_ID}")));
}

#[test]
fn scope_line_is_visible() {
    let (text, _) = run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &[]);
    assert!(is_shown(&text, "name search enabled"));
}

#[test]
fn at_sign_autocomplete_adds_prompt_scope() {
    let (text, _) = run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b" @pr"),
            (Wait::Secs(1.0), b"\t"),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    assert!(is_shown(&text, "prompt search enabled"));
}

#[test]
fn ctrl_n_enter_starts_new_chat_in_highlighted_folder() {
    let fixture = Fixture::new();
    let (_, result) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b"\x1b[B"),
            (Wait::Secs(0.5), b"\x0e"),
            (Wait::Secs(0.5), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    let expected = format!("args= pwd={}", fixture.older_project().display());
    assert_eq!(result, Some(expected));
}

#[test]
fn enter_on_missing_folder_then_enter_creates_it() {
    let fixture = Fixture::new();
    let target = fixture.root.join("made/here");
    let typed = target.to_string_lossy().into_owned();
    let (text, result) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, typed.as_bytes()),
            (Wait::Secs(0.6), ENTER),
            (Wait::Secs(0.6), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    assert!(is_shown(&text, "and start a chat there?"));
    assert!(target.is_dir());
    assert_eq!(result, Some(format!("args= pwd={}", target.display())));
}

#[test]
fn esc_on_the_create_offer_creates_nothing() {
    let fixture = Fixture::new();
    let target = fixture.root.join("never/made");
    let typed = target.to_string_lossy().into_owned();
    let (_, result) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, typed.as_bytes()),
            (Wait::Secs(0.6), ENTER),
            (Wait::Secs(0.6), ESC),
            (Wait::Secs(0.6), ESC),
            (Wait::Secs(0.6), ESC),
        ],
        &[],
    );
    assert!(result.is_none());
    assert!(!fixture.root.join("never").exists());
}

#[test]
fn at_folder_tab_walks_into_a_folder() {
    let fixture = Fixture::new();
    let (text, result) = fixture.run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b"@fo"),
            (Wait::Secs(0.5), b"\t"),
            (Wait::Secs(0.5), b"\t"),
            (Wait::Secs(0.5), b"\x1b[B"),
            (Wait::Secs(0.5), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    assert!(is_shown(&text, "FOLDERS"));
    let expected = format!("args= pwd={}/inner", fixture.project().display());
    assert_eq!(result, Some(expected));
}

#[test]
fn status_menu_opens_and_closes() {
    let (text, _) = run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, b"\x1bOP"),
            (STATUS_DRAWN, ESC),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    let opened = text.rfind("Platform");
    assert!(opened.is_some());
    assert!(is_shown(&text[opened.unwrap()..], "RECENT CHATS"));
}

#[test]
fn custom_skin_loads() {
    let fixture = Fixture::new();
    fixture.write_skin("test", "[text]\nbrand = \"TestBrand\"\n");
    let (text, _) = fixture.run(
        &[INTRO_KEY, (PICKER_DRAWN, ESC)],
        &[("CLAUDE_LAUNCHER_SKIN", "test")],
    );
    assert!(is_shown(&text, "TestBrand"));
}

fn describe_tail(output: &[u8]) -> String {
    let start = output.len().saturating_sub(2000);
    format!(
        "{:?}",
        String::from_utf8_lossy(&output[start..]).into_owned()
    )
}

fn remove_colors(text: &str) -> String {
    let mut parts = text.split("\x1b[");
    let mut plain = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part.find(|character: char| !character.is_ascii_digit() && character != ';');
        match end.filter(|end| part[*end..].starts_with('m')) {
            Some(end) => plain.push_str(&part[end + 1..]),
            None => plain.push_str(&format!("\x1b[{part}")),
        }
    }
    plain
}

fn strip_escapes(text: &str) -> String {
    let mut plain = String::new();
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\x1b' {
            plain.push(character);
            continue;
        }
        if chars.next_if_eq(&'[').is_none() {
            continue;
        }
        while chars.next_if(|next| !next.is_ascii_alphabetic()).is_some() {}
        chars.next();
    }
    plain
}

#[test]
fn hook_subcommand_prints_terminal_sequence() {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_claude-launcher"))
        .arg("hook")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let input = serde_json::json!({"hook_event_name": "Stop", "cwd": "/work/demo"});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let sequence = parsed["terminalSequence"].as_str().unwrap();
    assert!(sequence.contains("9;4;2;100"));
    assert!(sequence.contains("! demo"));
}

#[test]
fn launcher_passes_settings_and_env_when_hooks_file_exists() {
    let fixture = Fixture::new();
    fixture.write_settings("welcome_done = true\n");
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    let hooks = fixture.home().join(".claude/launcher/tab-hooks.json");
    assert!(hooks.is_file());
    let expected = format!(
        "args=--settings {} --resume {SESSION_ID} pwd={}",
        hooks.display(),
        fixture.project().display()
    );
    assert_eq!(result, Some(expected));
    let env_result = fs::read_to_string(fixture.env_result_path()).unwrap();
    assert_eq!(env_result.trim(), "title_off=1");
    assert!(text.contains("\x1b]9;4;0;0\x07\x1b]2;Demo Chat\x07"));
    assert!(text.contains("\x1b]9;4;0;0\x07\x1b]2;\x07"));
}

#[test]
fn everywhere_mode_starts_claude_without_settings_flag() {
    let fixture = Fixture::new();
    fixture.write_tab_status("\"everywhere\"");
    let (text, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert_eq!(
        result,
        Some(format!(
            "args=--resume {SESSION_ID} pwd={}",
            fixture.project().display()
        ))
    );
    let env_result = fs::read_to_string(fixture.env_result_path()).unwrap();
    assert_eq!(env_result.trim(), "title_off=");
    let claude = fixture.home().join(".claude");
    assert!(!claude.join("launcher/tab-hooks.json").exists());
    let global = fs::read_to_string(claude.join("settings.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&global).unwrap();
    let command = parsed["hooks"]["SessionEnd"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.ends_with("claude-launcher\" hook"), "{command}");
    assert_eq!(parsed["env"]["CLAUDE_CODE_DISABLE_TERMINAL_TITLE"], "1");
    assert!(text.contains("\x1b]9;4;0;0\x07\x1b]2;\x07"));
}

#[test]
fn turning_tab_status_off_removes_the_hooks_file_and_the_flags() {
    let fixture = Fixture::new();
    let hooks = fixture.home().join(".claude/launcher/tab-hooks.json");
    fs::write(&hooks, "{}").unwrap();
    let (_, result) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    assert!(!hooks.exists());
    assert!(result.unwrap().starts_with("args=--resume "));
}

#[test]
fn the_list_is_reloaded_after_claude_exits() {
    let fixture = Fixture::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let entry = serde_json::json!({
        "display": "later prompt",
        "project": fixture.project().to_str().unwrap(),
        "timestamp": now,
        "sessionId": NEW_SESSION_ID,
    });
    let transcript = serde_json::json!({"customTitle": "Fresh Chat Title"});
    let claude = fixture.home().join(".claude");
    fs::write(fixture.root.join("new_history"), format!("{entry}\n")).unwrap();
    fs::write(
        fixture.root.join("new_transcript"),
        format!("{transcript}\n"),
    )
    .unwrap();
    fixture.write_stub_claude_running(&format!(
        "cat {root}/new_history >> {claude}/history.jsonl\ncp {root}/new_transcript {claude}/projects/proj/{NEW_SESSION_ID}.jsonl",
        root = fixture.root.display(),
        claude = claude.display()
    ));
    let (text, _) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ENTER), BACK_AND_LEAVE], &[]);
    let after_stub = &text[text.rfind(STUB_DONE).unwrap()..];
    assert!(is_shown(after_stub, "Fresh Chat Title"));
}

const WELCOME_DRAWN: Wait = Wait::Text("Welcome to Claude Launcher");

#[test]
fn welcome_shows_on_first_run() {
    let fixture = Fixture::new();
    fixture.require_welcome();
    let (text, _) = fixture.run(&[INTRO_KEY, (WELCOME_DRAWN, ESC), (PICKER_DRAWN, ESC)], &[]);
    let plain = strip_escapes(&text);
    assert!(is_shown(&plain, "Welcome to Claude Launcher"), "{plain}");
    assert!(is_shown(&plain, "Open by typing ccl"));
    assert!(is_shown(&plain, "Show on the tab when Claude waits"));
    assert!(!is_shown(&plain, "Show in the Windows Terminal menu"));
}

#[test]
fn esc_skips_the_welcome_for_good() {
    let fixture = Fixture::new();
    fixture.require_welcome();
    fixture.run(&[INTRO_KEY, (WELCOME_DRAWN, ESC), (PICKER_DRAWN, ESC)], &[]);
    let (text, _) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &[]);
    assert!(is_shown(&text, "RECENT CHATS"));
    assert!(!is_shown(&text, "Welcome to Claude Launcher"));
    assert!(!fixture.home().join(".local/bin/claude-launcher").exists());
    let settings =
        fs::read_to_string(fixture.home().join(".claude/launcher/settings.toml")).unwrap();
    assert!(settings.contains("welcome_done = true"), "{settings}");
}

#[test]
fn enter_with_ccl_on_installs_it() {
    let fixture = Fixture::new();
    fixture.require_welcome();
    fixture.run(
        &[INTRO_KEY, (WELCOME_DRAWN, ENTER), (PICKER_DRAWN, ESC)],
        &[],
    );
    let bin = fixture.home().join(".local/bin");
    assert!(bin.join("claude-launcher").is_file());
    let link = fs::symlink_metadata(bin.join("ccl")).unwrap();
    assert!(link.file_type().is_symlink());
    assert_eq!(
        fs::read_link(bin.join("ccl")).unwrap(),
        Path::new("claude-launcher")
    );
    let settings =
        fs::read_to_string(fixture.home().join(".claude/launcher/settings.toml")).unwrap();
    assert!(settings.contains("welcome_done = true"), "{settings}");
}

#[test]
fn ctrl_o_lists_the_setup_rows() {
    let (text, _) = run(
        &[
            INTRO_KEY,
            (PICKER_DRAWN, CTRL_O),
            (SETTINGS_DRAWN, ESC),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    let plain = strip_escapes(&text);
    assert!(is_shown(&plain, "THIS COMPUTER"), "{plain}");
    assert!(is_shown(&plain, "Open by typing ccl"));
    assert!(is_shown(&plain, "Show on the tab when Claude waits"));
}

const KEEP_DRAWN: Wait = Wait::Text("Keep your chats");

#[test]
fn keeping_chats_is_asked_once_and_raises_the_limit() {
    let fixture = Fixture::new();
    fixture.write_claude_settings("{\"theme\": \"dark\"}");
    fixture.run(&[INTRO_KEY, (KEEP_DRAWN, ENTER), (PICKER_DRAWN, ESC)], &[]);
    let saved = fs::read_to_string(fixture.home().join(".claude/settings.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(parsed["cleanupPeriodDays"], 3650);
    assert_eq!(parsed["theme"], "dark");
    let (text, _) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &[]);
    assert!(!is_shown(&text, "Keep your chats"));
}

#[test]
fn a_logged_out_user_can_sign_in_or_do_it_later() {
    let fixture = Fixture::new();
    fixture.write_account_answers(r#"{"loggedIn":false,"apiProvider":"firstParty"}"#, "{}");
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (Wait::Text("You are not signed in"), ESC),
            (Wait::Secs(1.0), ESC),
        ],
        &[],
    );
    assert!(is_shown(&text, "Sign in now"));
    assert!(is_shown(&text, "Sign in any time in Ctrl+O"));
}

#[test]
fn the_header_shows_the_limits_claude_reports() {
    let fixture = Fixture::new();
    fixture.write_account_answers(
        r#"{"loggedIn":true,"apiProvider":"firstParty"}"#,
        r#"{"num_turns":0,"result":"Current session: 19% used\nCurrent week (all models): 86% used"}"#,
    );
    let (text, _) = fixture.run(&[INTRO_KEY, (Wait::Text("86%"), ESC)], &[]);
    assert!(is_shown(&text, "19% used"));
}

#[test]
fn a_chat_tab_keeps_running_while_home_is_shown() {
    let fixture = Fixture::new();
    fixture.write_settings("welcome_done = true\nkeep_prompt_done = true\nnew_view = true\n");
    fixture
        .write_stub_claude_running("echo 'TAB-READY'\nread answer\necho \"GOT-$answer\"\nsleep 60");
    let (text, result) = fixture.run(
        &[
            INTRO_KEY,
            (MANAGER_DRAWN, ENTER),
            (Wait::Text("TAB-READY"), b"hello\r"),
            (Wait::Text("GOT-hello"), b"\x1b0"),
            (Wait::Secs(1.5), b"\x11"),
            (Wait::Text("background"), b"s"),
        ],
        &[],
    );
    assert!(text.contains("STATUS=10"), "{}", strip_escapes(&text));
    let result = result.unwrap();
    assert!(result.contains("chat-tab-hooks.json"), "{result}");
    assert!(
        result.contains(&format!("--resume {SESSION_ID}")),
        "{result}"
    );
}

fn write_program(path: &Path, text: &str) {
    fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    make_executable(path);
}

fn install_from_npm(fixture: &Fixture, seconds: u32) {
    let folder = fixture
        .root
        .join("lib/node_modules/@barandev/claude-launcher/bin");
    fs::create_dir_all(&folder).unwrap();
    let exe = folder.join("claude-launcher").display().to_string();
    fs::copy(env!("CARGO_BIN_EXE_claude-launcher"), &exe).unwrap();
    let bin = fixture.root.join("bin");
    write_program(
        &bin.join("claude-launcher"),
        &format!("exec '{exe}' \"$@\""),
    );
    let next = fixture.root.join("next");
    write_program(
        &next,
        &format!(
            "[ \"$1\" = --version ] && echo 'claude-launcher 9.9.9' && exit 0\necho NEW-ONE-STARTS\nCLAUDE_LAUNCHER_NO_UPDATE_CHECK=1 exec '{exe}.old' \"$@\""
        ),
    );
    write_program(
        &bin.join("npm"),
        &format!(
            "sleep {seconds}; echo \"$*\" > {root}/npm_was_asked; mv '{exe}' '{exe}.old'; cp {next} '{exe}'",
            root = fixture.root.display(),
            next = next.display()
        ),
    );
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(
        fixture.home().join(".claude/launcher/update-check.json"),
        format!(r#"{{"checked_at":{now},"latest":"9.9.9","source":"Npm"}}"#),
    )
    .unwrap();
}

#[test]
fn an_update_installs_while_a_chat_works_and_brings_the_chat_back() {
    let fixture = Fixture::new();
    fixture.write_settings(NEW_VIEW_SETTINGS);
    fixture.write_stub_claude_running(&format!(
        "echo \"$*\" >> {}/opened\nprintf '\\033]2;ccl-tab|working||Demo\\007TAB-READY\\n'\nsleep 7\nprintf '\\033]2;ccl-tab|your_turn||Demo\\007> /bg\\n/background\\n'\nsleep 60",
        fixture.root.display()
    ));
    let transcript = fixture
        .home()
        .join(format!(".claude/projects/proj/{SESSION_ID}.jsonl"));
    let message = r#"{"type":"user","message":{"role":"user","content":"fix the login bug"}}"#;
    let text = fs::read_to_string(&transcript).unwrap();
    fs::write(&transcript, format!("{text}{message}\n")).unwrap();
    install_from_npm(&fixture, 3);
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (Wait::Text("9.9.9 is out"), ENTER),
            (Wait::Secs(1.0), ENTER),
            (Wait::Text("TAB-READY"), b"\x1b0"),
            (Wait::Text("9.9.9 is installed"), b""),
            (Wait::Text("9.9.9 is ready"), ENTER),
            (Wait::Text("NEW-ONE-STARTS"), b""),
            (Wait::Secs(4.0), b"\x11"),
            (Wait::Secs(1.0), b"s"),
        ],
        &[],
    );
    assert!(text.contains("STATUS=10"), "{}", strip_escapes(&text));
    let asked = fs::read_to_string(fixture.root.join("npm_was_asked")).unwrap();
    assert_eq!(
        asked.trim(),
        "i -g --prefer-online @barandev/claude-launcher@9.9.9"
    );
    let opened = fs::read_to_string(fixture.root.join("opened")).unwrap();
    let resumed = format!("--resume {SESSION_ID}");
    assert_eq!(opened.matches(&resumed).count(), 2, "{opened}");
    let new_part = text.split("NEW-ONE-STARTS").last().unwrap_or_default();
    assert!(!is_shown(new_part, "press any key"));
}

#[test]
fn an_update_that_replaces_the_program_keeps_the_hooks_working() {
    let fixture = Fixture::new();
    fixture.write_settings(&format!("{NEW_VIEW_SETTINGS}tab_status = \"everywhere\"\n"));
    fixture.write_stub_claude();
    install_from_npm(&fixture, 0);
    let folder = fixture
        .root
        .join("lib/node_modules/@barandev/claude-launcher/bin");
    let exe = folder.join("claude-launcher").display().to_string();
    let next = fixture.root.join("next");
    write_program(
        &next,
        "[ \"$1\" = --version ] && echo 'claude-launcher 9.9.9' && exit 0\necho NEW-ONE-STARTS",
    );
    write_program(
        &fixture.root.join("bin/npm"),
        &format!("rm '{exe}'; cp {} '{exe}'", next.display()),
    );
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (Wait::Text("9.9.9 is out"), ENTER),
            (Wait::Text("9.9.9 is ready"), ENTER),
            (Wait::Text("NEW-ONE-STARTS"), b""),
        ],
        &[],
    );
    assert!(text.contains("STATUS=0"), "{}", strip_escapes(&text));
    let hooks = fs::read_to_string(fixture.home().join(".claude/settings.json")).unwrap();
    assert!(hooks.contains(&format!("\\\"{exe}\\\" hook")), "{hooks}");
    assert!(!hooks.contains("(deleted)"), "{hooks}");
}

#[test]
fn home_notices_when_a_background_chat_starts_waiting() {
    let fixture = Fixture::new();
    fixture.write_settings(NEW_VIEW_SETTINGS);
    let describe =
        |state| format!(r#"[{{"id":"bg123","sessionId":"{SESSION_ID}","state":"{state}"}}]"#);
    let sessions = fixture.root.join("sessions");
    fs::write(&sessions, describe("working")).unwrap();
    fixture.write_stub_claude_running(&format!(
        "echo 'ATTACHED'\nsleep 2\necho '{}' > {}\nsleep 60",
        describe("waiting"),
        sessions.display()
    ));
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (MANAGER_DRAWN, ENTER),
            (Wait::Text("ATTACHED"), b"\x1b0"),
            (Wait::Text("is waiting for your answer"), b"\x11"),
        ],
        &[],
    );
    assert!(text.contains("STATUS=10"), "{}", strip_escapes(&text));
}

#[test]
fn a_new_chat_is_not_opened_twice_from_home() {
    let fixture = Fixture::new();
    fixture.write_settings(NEW_VIEW_SETTINGS);
    let root = fixture.root.display();
    fixture.write_stub_claude_running(&format!(
        "echo \"$*\" >> {root}/opened\necho \"[{{\\\"pid\\\":$$,\\\"sessionId\\\":\\\"{SESSION_ID}\\\"}}]\" > {root}/sessions\necho 'TAB-READY'\nsleep 60"
    ));
    let (text, _) = fixture.run(
        &[
            INTRO_KEY,
            (MANAGER_DRAWN, b"\x0e"),
            (Wait::Secs(1.0), ENTER),
            (Wait::Text("TAB-READY"), b"\x1b0"),
            (Wait::Secs(0.5), ENTER),
            (Wait::Secs(2.0), b"\x1b0"),
            (Wait::Secs(1.0), b"\x11"),
            (Wait::Text("background"), b"s"),
        ],
        &[],
    );
    assert!(text.contains("STATUS=10"), "{}", strip_escapes(&text));
    let opened = fs::read_to_string(fixture.root.join("opened")).unwrap();
    assert_eq!(opened.lines().count(), 1, "{opened}");
}

fn close_a_background_chat(answer: &'static [u8]) -> (String, Option<String>) {
    let fixture = Fixture::new();
    fixture.write_settings("welcome_done = true\nkeep_prompt_done = true\nnew_view = true\n");
    fixture.write_stub_claude_running("echo 'ATTACHED'\nsleep 60");
    let session = format!(r#"[{{"id":"bg123","sessionId":"{SESSION_ID}","state":"working"}}]"#);
    fs::write(fixture.root.join("sessions"), session).unwrap();
    let (text, result) = fixture.run(
        &[
            INTRO_KEY,
            (MANAGER_DRAWN, ENTER),
            (Wait::Text("ATTACHED"), b"\x1bOQ"),
            (Wait::Secs(0.5), b"x"),
            (Wait::Text("Leave it running"), answer),
            (Wait::Secs(1.5), b"\x11"),
        ],
        &[],
    );
    assert!(text.contains("STATUS=10"), "{}", strip_escapes(&text));
    let stopped = fs::read_to_string(fixture.root.join("stopped")).ok();
    (result.unwrap(), stopped)
}

#[test]
fn closing_a_background_chat_stops_it_only_when_asked() {
    let (args, stopped) = close_a_background_chat(b"b");
    assert!(args.contains("attach bg123"), "{args}");
    assert_eq!(stopped, None);
    let (_, stopped) = close_a_background_chat(b"s");
    assert_eq!(stopped.as_deref().map(str::trim), Some("bg123"));
}

const NEW_VIEW_SETTINGS: &str = "welcome_done = true\nkeep_prompt_done = true\nnew_view = true\n";
const TO_NEW_VIEW_ROW: &[u8] = b"\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B\x1b[B";

fn is_new_view_on(fixture: &Fixture) -> bool {
    fs::read_to_string(fixture.home().join(".claude/launcher/settings.toml"))
        .unwrap()
        .contains("new_view = true")
}

fn leave_the_new_view(answer: &'static [u8], quit: Steps) -> Fixture {
    let fixture = Fixture::new();
    fixture.write_settings(NEW_VIEW_SETTINGS);
    fixture.write_stub_claude_running("echo 'TABREADY'\nsleep 60");
    let toggle = [
        INTRO_KEY,
        (MANAGER_DRAWN, ENTER),
        (Wait::Text("TABREADY"), b"\x1b0".as_slice()),
        (Wait::Secs(1.0), CTRL_O),
        (Wait::Text("Agent manager mode"), TO_NEW_VIEW_ROW),
        (Wait::Secs(0.5), ENTER),
        (Wait::Text("one chat at a time, so"), answer),
    ];
    fixture.run(&[&toggle, quit].concat(), &[]);
    fixture
}

#[test]
fn the_new_view_turns_off_only_after_its_chats_are_closed() {
    let quit = (Wait::Secs(1.0), b"\x11".as_slice());
    let stop_chats = (Wait::Secs(1.0), b"s".as_slice());
    assert!(is_new_view_on(&leave_the_new_view(
        ESC,
        &[quit, stop_chats]
    )));
    assert!(!is_new_view_on(&leave_the_new_view(b"s", &[quit])));
}

#[cfg(target_os = "linux")]
#[test]
fn an_editor_terminal_suggests_a_better_one_until_you_choose_to_stay() {
    let fixture = Fixture::new();
    let opened = fixture.root.join("opened");
    let terminal = fixture.root.join("bin").join("kitty");
    fs::write(
        &terminal,
        format!(
            "#!/bin/sh\necho \"$1 in $PWD, was ${{TERM_PROGRAM:-gone}}\" > {}\n",
            opened.display()
        ),
    )
    .unwrap();
    make_executable(&terminal);
    let editor = [("TERM_PROGRAM", "vscode"), ("DISPLAY", ":0")];
    let question = Wait::Text("kitty works better");
    let (text, started) = fixture.run(&[(question, b"\r")], &editor);
    assert_eq!(started, None);
    assert!(text.contains("STATUS=0"), "{text}");
    let words = fs::read_to_string(&opened).unwrap();
    assert!(words.contains("claude-launcher in "), "{words}");
    assert!(
        words.contains(&format!("in {}, was gone", fixture.root.display())),
        "{words}"
    );
    fs::remove_file(&opened).unwrap();
    let stay = [(question, ESC), INTRO_KEY, (PICKER_DRAWN, ESC)];
    fixture.run(&stay, &editor);
    let (text, _) = fixture.run(&[INTRO_KEY, (PICKER_DRAWN, ESC)], &editor);
    assert!(!is_shown(&text, "kitty works better"));
    assert!(!opened.exists());
}

#[test]
fn an_updated_launcher_introduces_the_manager_once_and_enter_opens_the_tutorial() {
    let fixture = Fixture::new();
    let opened = fixture.root.join("opened");
    for name in ["xdg-open", "open"] {
        let opener = fixture.root.join("bin").join(name);
        fs::write(
            &opener,
            format!("#!/bin/sh\necho \"$1\" >> {}\n", opened.display()),
        )
        .unwrap();
        make_executable(&opener);
    }
    fs::write(
        fixture.home().join(".claude/launcher/settings.toml"),
        "welcome_done = true\nstar_prompt_done = true\nlast_run_version = \"1.0.0\"\n",
    )
    .unwrap();
    let card = "Introducing Agent manager mode";
    let (_, started) = fixture.run(
        &[
            INTRO_KEY,
            (Wait::Text("What's new"), b"\r\r\r\r"),
            (Wait::Text(card), b"\r\r"),
            (MANAGER_DRAWN, ESC),
        ],
        &[],
    );
    assert_eq!(started, None);
    let page = fs::read_to_string(&opened).unwrap();
    assert_eq!(
        page.trim(),
        "https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md"
    );
    let (text, _) = fixture.run(&[INTRO_KEY, (MANAGER_DRAWN, ESC)], &[]);
    assert!(!is_shown(&text, card));
}

#[test]
fn the_old_view_opens_a_background_chat_where_it_runs() {
    let fixture = Fixture::new();
    fixture.write_settings("welcome_done = true\nkeep_prompt_done = true\n");
    fs::write(
        fixture.home().join(".claude/launcher/chat-tab-hooks.json"),
        "{}",
    )
    .unwrap();
    let session = format!(r#"[{{"id":"bg123","sessionId":"{SESSION_ID}","state":"working"}}]"#);
    fs::write(fixture.root.join("sessions"), session).unwrap();
    let (_, result) = fixture.run(
        &[
            INTRO_KEY,
            (Wait::Text("in the background"), ENTER),
            (Wait::Returned, ESC),
        ],
        &[],
    );
    let result = result.unwrap();
    assert!(result.contains("args=attach bg123"), "{result}");
}

#[test]
fn a_tab_reports_its_state_in_the_fixed_form() {
    let fixture = Fixture::new();
    let output = run_hook_with(
        &fixture,
        &format!(
            r#"{{"hook_event_name":"PermissionRequest","tool_name":"Bash","cwd":"{}"}}"#,
            fixture.project().display()
        ),
        &[("CLAUDE_LAUNCHER_TAB", "1")],
    );
    assert!(output.contains("ccl-tab|approval|Bash|"), "{output}");
}

#[test]
fn undo_copies_a_folder_before_each_message_only_when_it_is_on() {
    let fixture = Fixture::new();
    let message = format!(
        r#"{{"hook_event_name":"UserPromptSubmit","prompt":"add a page","session_id":"a","cwd":"{}"}}"#,
        fixture.project().display()
    );
    let undo = fixture.home().join(".claude/launcher/undo");
    fixture.write_settings("new_view = true\n");
    run_hook_with(&fixture, &message, &[]);
    assert!(!undo.exists());
    fs::create_dir_all(&undo).unwrap();
    fs::write(
        undo.join("folders.toml"),
        "all_folders = true\nfolders = []\n",
    )
    .unwrap();
    fs::write(fixture.project().join("page.txt"), "one").unwrap();
    run_hook_with(&fixture, &message, &[]);
    let stores: Vec<PathBuf> = fs::read_dir(&undo)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    assert_eq!(stores.len(), 1);
    let list = fs::read_to_string(stores[0].join("snapshots.jsonl")).unwrap();
    assert!(list.contains("add a page"), "{list}");
    assert!(!fixture.project().join(".git").exists());
}

fn run_hook_with(fixture: &Fixture, input: &str, env: Env) -> String {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_claude-launcher"));
    command
        .arg("hook")
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const OUTDATED: Wait = Wait::Text("Your Claude is outdated");

#[test]
fn an_outdated_claude_is_updated_before_a_chat_opens() {
    let fixture = Fixture::new();
    fixture.write_claude_versions("2.1.300 (Claude Code)", "2.1.355 (Claude Code)", "Updated");
    let (_, result) = fixture.run(
        &[
            INTRO_KEY,
            (OUTDATED, ENTER),
            (Wait::Text("Claude is now 2.1.355"), ENTER),
            BACK_AND_LEAVE,
        ],
        &[],
    );
    assert!(result.unwrap().contains(SESSION_ID));
}

#[test]
fn esc_on_an_outdated_claude_closes_the_launcher() {
    let fixture = Fixture::new();
    fixture.write_claude_versions("2.1.300 (Claude Code)", "2.1.355 (Claude Code)", "Updated");
    let (_, result) = fixture.run(&[INTRO_KEY, (OUTDATED, ESC)], &[]);
    assert_eq!(result, None);
    let version = fs::read_to_string(fixture.root.join("version")).unwrap();
    assert!(version.starts_with("2.1.300"));
}

fn read_tab_hooks_of(version: &str, before: Steps) -> String {
    let fixture = Fixture::new();
    fixture.write_settings(NEW_VIEW_SETTINGS);
    fixture.write_stub_claude_running("echo 'TABREADY'\nsleep 60");
    fixture.write_claude_versions(version, version, "Run winget upgrade Anthropic.ClaudeCode");
    let open_and_quit = [
        (Wait::Secs(1.5), ENTER),
        (Wait::Text("TABREADY"), b"\x1b0".as_slice()),
        (Wait::Secs(1.0), b"\x11".as_slice()),
        (Wait::Secs(1.0), b"s".as_slice()),
    ];
    fixture.run(&[before, &open_and_quit].concat(), &[]);
    fs::read_to_string(fixture.home().join(".claude/launcher/chat-tab-hooks.json")).unwrap()
}

#[test]
fn a_claude_that_cannot_update_itself_gets_only_the_hooks_it_knows() {
    let keep_old = [
        INTRO_KEY,
        (OUTDATED, ENTER),
        (
            Wait::Text("Run winget upgrade Anthropic.ClaudeCode"),
            b"g".as_slice(),
        ),
    ];
    assert!(!read_tab_hooks_of("2.1.300 (Claude Code)", &keep_old).contains("Interrupt"));
    let current = [INTRO_KEY, (MANAGER_DRAWN, b"".as_slice())];
    assert!(read_tab_hooks_of("2.1.355 (Claude Code)", &current).contains("Interrupt"));
}

#[test]
fn a_light_skin_starts_claude_with_its_light_theme() {
    let fixture = Fixture::new();
    fixture.write_settings(&format!("{NEW_VIEW_SETTINGS}skin = \"bubblegum\"\n"));
    fixture.write_stub_claude_running("echo 'TABREADY'\nsleep 60");
    let (_, result) = fixture.run(
        &[
            (Wait::Secs(2.0), KEY_X),
            (MANAGER_DRAWN, ENTER),
            (Wait::Text("TABREADY"), b"\x1b0"),
            (Wait::Secs(1.0), b"\x11"),
            (Wait::Secs(1.0), b"s"),
        ],
        &[],
    );
    assert!(result.unwrap().contains("chat-settings.json"));
    let settings = fixture.home().join(".claude/launcher/chat-settings.json");
    let settings: serde_json::Value = serde_json::from_slice(&fs::read(settings).unwrap()).unwrap();
    assert_eq!(settings["theme"], "light");
    assert!(settings["hooks"]["Stop"].is_array());
}
