use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use claude_launcher::chats::Chat;
use claude_launcher::chats::index::{IndexProgress, load_indexed_chats};
use claude_launcher::features::chat_wrap::compositor::Compositor;
use claude_launcher::features::chat_wrap::look::build_chat_look;
use claude_launcher::features::intro::intro_frame;
use claude_launcher::features::picker::folders::FolderList;
use claude_launcher::scene::{ImageSet, Scene};
use claude_launcher::search::{Searcher, parse_query};
use claude_launcher::skin::builtin_skin;
use claude_launcher::term::{ColorMode, Painter, detect_caps};

const COLUMNS: usize = 200;
const ROWS: usize = 50;
const FRAME_COUNT: usize = 300;
const SAMPLE_SPAN: Duration = Duration::from_secs(3);
const FIRST_FRAME_MARK: &[u8] = b"\x1b[48;2;";

struct Row {
    name: &'static str,
    rust: String,
    python: &'static str,
    budget: String,
    is_met: bool,
    is_asserted: bool,
}

fn binary_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_claude-launcher"))
}

fn measure_first_frame() -> Duration {
    let started = Instant::now();
    let caps = detect_caps(&|name| std::env::var(name).ok(), cfg!(windows), false);
    let skin = builtin_skin();
    let cache = tempfile::tempdir().unwrap();
    let (images, _) = ImageSet::load(&skin, caps.colors, COLUMNS, ROWS - 1, cache.path());
    let scene = Scene::new(&skin, COLUMNS, ROWS - 1);
    let canvas = intro_frame(&scene, &skin, &images, 0.0, 0.0, "hello", "ready", COLUMNS);
    let lines = canvas.to_lines(&Painter::new(caps.colors, caps.unicode));
    let elapsed = started.elapsed();
    assert!(!lines.is_empty());
    elapsed
}

fn measure_average_frame() -> Duration {
    let skin = builtin_skin();
    let cache = tempfile::tempdir().unwrap();
    let (images, _) = ImageSet::load(&skin, ColorMode::TrueColor, COLUMNS, ROWS - 1, cache.path());
    let scene = Scene::new(&skin, COLUMNS, ROWS - 1);
    let painter = Painter::new(ColorMode::TrueColor, true);
    let started = Instant::now();
    let mut line_total = 0;
    for index in 0..FRAME_COUNT {
        let t = 0.5 + index as f32 / 30.0;
        let canvas = intro_frame(&scene, &skin, &images, t, 0.0, "hello", "ready", COLUMNS);
        line_total += canvas.to_lines(&painter).len();
    }
    assert!(line_total > 0);
    started.elapsed() / FRAME_COUNT as u32
}

fn measure_average_chat_frame() -> Duration {
    let look = build_chat_look(&builtin_skin());
    let mut compositor = Compositor::new(look, COLUMNS as u16, ROWS as u16);
    for row in 1..=ROWS {
        let text = "a line of chat text ".repeat(COLUMNS / 20);
        compositor.on_output(format!("\x1b[{row};1H{text}").as_bytes());
    }
    compositor.render();
    let started = Instant::now();
    let mut byte_total = 0;
    for index in 0..FRAME_COUNT {
        let row = index % ROWS + 1;
        compositor.on_output(format!("\x1b[{row};1Hworking {index}").as_bytes());
        byte_total += compositor.render().len();
    }
    assert!(byte_total > 0);
    started.elapsed() / FRAME_COUNT as u32
}

fn measure_warm_index(claude_dir: &Path) -> Duration {
    let cache = tempfile::tempdir().unwrap();
    load_indexed_chats(claude_dir, cache.path(), &IndexProgress::default());
    (0..5)
        .map(|_| {
            let started = Instant::now();
            load_indexed_chats(claude_dir, cache.path(), &IndexProgress::default());
            started.elapsed()
        })
        .max()
        .unwrap()
}

fn find_real_claude_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let dir = PathBuf::from(home).join(".claude");
    dir.join("history.jsonl").is_file().then_some(dir)
}

fn write_fixture_history(claude_dir: &Path) {
    let projects = claude_dir.join("projects/fixture");
    std::fs::create_dir_all(&projects).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let words = [
        "fix", "login", "bug", "add", "tests", "refactor", "api", "layout", "release", "config",
    ];
    let mut history = String::new();
    for chat in 0..50u64 {
        let id = format!("00000000-0000-0000-0000-{chat:012}");
        for prompt in 0..300u64 {
            let display = format!(
                "{} the {} {} number {}",
                words[(prompt % 10) as usize],
                words[((prompt + chat) % 10) as usize],
                words[((prompt * 7 + chat) % 10) as usize],
                prompt
            );
            let entry = serde_json::json!({
                "display": display,
                "project": format!("/work/project-{}", chat % 7),
                "timestamp": now - chat * 60_000 - prompt,
                "sessionId": id,
            });
            history.push_str(&format!("{entry}\n"));
        }
        let transcript = serde_json::json!({"customTitle": format!("Fixture chat {chat}")});
        std::fs::write(
            projects.join(format!("{id}.jsonl")),
            format!("{transcript}\n"),
        )
        .unwrap();
    }
    std::fs::write(claude_dir.join("history.jsonl"), history).unwrap();
}

fn load_every_chat(claude_dir: &Path) -> Vec<Chat> {
    let cache = tempfile::tempdir().unwrap();
    load_indexed_chats(claude_dir, cache.path(), &IndexProgress::default())
}

fn measure_slowest_search(claude_dir: &Path) -> Duration {
    let chats = load_every_chat(claude_dir);
    assert!(!chats.is_empty());
    let queries = [
        "a",
        "fix",
        "login",
        "vee",
        "@prompt fix",
        "@prompt the",
        "@prompt add tests",
        "@name @prompt api",
        "zzzz",
        "claude launcher",
    ];
    let mut searcher = Searcher::new();
    let mut slowest = Duration::ZERO;
    for index in 0..20 {
        let query = parse_query(queries[index % queries.len()]);
        let started = Instant::now();
        let hits = searcher.search(&chats, &query);
        slowest = slowest.max(started.elapsed());
        assert!(hits.len() <= chats.len());
    }
    slowest
}

fn measure_folder_refreshes(claude_dir: &Path) -> (Duration, Duration) {
    let chats = load_every_chat(claude_dir);
    let home = claude_dir.parent().unwrap_or(claude_dir);
    let mut slowest_cold = Duration::ZERO;
    for typed in ["", "~/", "~/.claude/", "/work/"] {
        let mut folders = FolderList::new();
        let started = Instant::now();
        folders.refresh(&chats, typed, home);
        slowest_cold = slowest_cold.max(started.elapsed());
    }
    let mut folders = FolderList::new();
    folders.refresh(&chats, "", home);
    folders.refresh(&chats, "~/", home);
    let keystrokes = [
        "pro",
        "project-3",
        "~/.",
        "~/.c",
        "~/.cl",
        "~/.cla",
        "~/a",
        "~/zz",
    ];
    let mut slowest_warm = Duration::ZERO;
    for index in 0..20 {
        let started = Instant::now();
        folders.refresh(&chats, keystrokes[index % keystrokes.len()], home);
        slowest_warm = slowest_warm.max(started.elapsed());
    }
    (slowest_cold, slowest_warm)
}

#[cfg(windows)]
fn read_peak_kb(pid: u32) -> u64 {
    use std::process::Command;
    let output = Command::new("powershell")
        .env_remove("PSModulePath")
        .args([
            "-NoProfile",
            "-Command",
            &format!("(Get-Process -Id {pid}).PeakWorkingSet64"),
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let bytes: u64 = text
        .trim()
        .parse()
        .expect("could not read PeakWorkingSet64");
    bytes / 1024
}

#[cfg(not(windows))]
fn read_peak_kb(pid: u32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

struct LaunchResult {
    first_frame: Option<Duration>,
    own_first_frame: Option<Duration>,
    peak_kb: u64,
}

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

fn write_input(writer: &SharedWriter, bytes: &[u8]) {
    let mut guard = writer.lock().unwrap();
    guard.write_all(bytes).unwrap();
    guard.flush().unwrap();
}

struct Draining {
    first_draw: mpsc::Receiver<Instant>,
    own_time: mpsc::Receiver<Duration>,
}

fn parse_trace(seen: &[u8]) -> Option<Duration> {
    let text = String::from_utf8_lossy(seen);
    let marker = "first-frame-us=";
    let rest = &text[text.find(marker)? + marker.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if rest.len() == digits.len() {
        return None;
    }
    Some(Duration::from_micros(digits.parse().ok()?))
}

fn start_draining(mut reader: Box<dyn Read + Send>, writer: SharedWriter) -> Draining {
    let (sender, first_draw) = mpsc::channel();
    let (own_sender, own_time) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        let mut seen: Vec<u8> = Vec::new();
        let mut has_sent = false;
        let mut has_traced = false;
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            let asks_for_cursor = buffer[..count].windows(4).any(|part| part == b"\x1b[6n");
            if asks_for_cursor {
                write_input(&writer, b"\x1b[1;1R");
            }
            if has_sent && has_traced {
                continue;
            }
            seen.extend_from_slice(&buffer[..count]);
            if !has_traced && let Some(own) = parse_trace(&seen) {
                has_traced = own_sender.send(own).is_ok();
            }
            if seen
                .windows(FIRST_FRAME_MARK.len())
                .any(|part| part == FIRST_FRAME_MARK)
            {
                has_sent = sender.send(Instant::now()).is_ok();
            }
        }
    });
    Draining {
        first_draw,
        own_time,
    }
}

fn write_scratch_home(home: &Path) -> PathBuf {
    let claude_dir = home.join(".claude");
    std::fs::create_dir_all(claude_dir.join("launcher")).unwrap();
    write_fixture_history(&claude_dir);
    let version = env!("CARGO_PKG_VERSION");
    std::fs::write(
        claude_dir.join("launcher/settings.toml"),
        format!(
            "welcome_done = true\nupdate_check = false\nstar_prompt_done = true\nkeep_prompt_done = true\nmanager_intro_done = true\nlast_run_version = \"{version}\"\n"
        ),
    )
    .unwrap();
    claude_dir
}

fn launch_until_timed() -> LaunchResult {
    let launch_once = || {
        let home = tempfile::tempdir().unwrap();
        launch_and_sample(home.path())
    };
    (0..4)
        .map(|_| launch_once())
        .find(|launch| launch.own_first_frame.is_some())
        .unwrap_or_else(launch_once)
}

fn launch_and_sample(home: &Path) -> LaunchResult {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: ROWS as u16,
            cols: COLUMNS as u16,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut command = CommandBuilder::new(binary_path());
    for name in ["USERPROFILE", "HOME", "LOCALAPPDATA", "APPDATA"] {
        command.env(name, home);
    }
    command.env("CLAUDE_CONFIG_DIR", write_scratch_home(home));
    command.env("CLAUDE_LAUNCHER_NAME", "Budget");
    command.env("CLAUDE_LAUNCHER_COLORS", "truecolor");
    command.env("CLAUDE_LAUNCHER_ASCII", "0");
    command.env("CLAUDE_LAUNCHER_TRACE", "1");
    let started = Instant::now();
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let writer: SharedWriter = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
    let draining = start_draining(pair.master.try_clone_reader().unwrap(), writer.clone());
    let pid = child.process_id().unwrap();
    thread::sleep(SAMPLE_SPAN / 2);
    write_input(&writer, b"x");
    thread::sleep(SAMPLE_SPAN / 2);
    assert!(
        child.try_wait().unwrap().is_none(),
        "the launcher exited before the sampling ended"
    );
    let peak_kb = read_peak_kb(pid);
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() && Instant::now() < deadline {
        write_input(&writer, b"\x1b");
        thread::sleep(Duration::from_millis(500));
    }
    let left_on_escape = child.try_wait().unwrap().is_some();
    let _ = child.kill();
    let _ = child.wait();
    assert!(left_on_escape, "the launcher did not leave on Esc");
    LaunchResult {
        first_frame: draining.first_draw.try_recv().ok().map(|at| at - started),
        own_first_frame: draining.own_time.try_recv().ok(),
        peak_kb,
    }
}

fn format_millis(duration: Duration) -> String {
    format!("{:.2} ms", duration.as_secs_f64() * 1000.0)
}

fn print_table(rows: &[Row]) {
    println!(
        "\n{:<38} {:>12} {:>22} {:>10} {:>5}",
        "metric", "rust", "python (2026-12-17)", "budget", "met"
    );
    for row in rows {
        println!(
            "{:<38} {:>12} {:>22} {:>10} {:>5}",
            row.name,
            row.rust,
            row.python,
            row.budget,
            match (row.is_asserted, row.is_met) {
                (false, _) => "-",
                (true, true) => "yes",
                (true, false) => "NO",
            }
        );
    }
}

fn row_for_duration(
    name: &'static str,
    value: Duration,
    python: &'static str,
    limit_ms: u64,
) -> Row {
    Row {
        name,
        rust: format_millis(value),
        python,
        budget: format!("{limit_ms} ms"),
        is_met: value < Duration::from_millis(limit_ms),
        is_asserted: true,
    }
}

#[test]
#[ignore]
fn budgets_are_met() {
    let first_frame = measure_first_frame();
    let frame = measure_average_frame();
    let size = std::fs::metadata(binary_path()).unwrap().len();
    let launch = launch_until_timed();
    let fixture = tempfile::tempdir().unwrap();
    let (search_dir, history_source) = match find_real_claude_dir() {
        Some(dir) => (dir, "real history"),
        None => {
            write_fixture_history(fixture.path());
            (fixture.path().to_path_buf(), "generated fixture")
        }
    };
    let slowest = measure_slowest_search(&search_dir);
    let warm_index = measure_warm_index(&search_dir);
    let chat_frame = measure_average_chat_frame();
    let (cold_folders, warm_folders) = measure_folder_refreshes(&search_dir);
    let peak_mb = launch.peak_kb as f64 / 1024.0;

    let own_first_frame = launch.own_first_frame.unwrap_or(Duration::from_secs(999));
    let pty_first_draw = launch.first_frame.unwrap_or(Duration::from_secs(999));
    let rows = vec![
        row_for_duration(
            "first frame (main to first draw)",
            own_first_frame,
            "120 ms (start)",
            30,
        ),
        Row {
            is_asserted: false,
            is_met: true,
            ..row_for_duration(
                "spawn to first draw (pty, +OS +ConPTY)",
                pty_first_draw,
                "n/a",
                30,
            )
        },
        row_for_duration("first frame (in process work)", first_frame, "n/a", 30),
        Row {
            name: "peak RAM (peak working set, 3 s)",
            rust: format!("{peak_mb:.1} MB"),
            python: "22 MB + 8 MB fzf",
            budget: "24 MB".to_string(),
            is_met: peak_mb < 24.0,
            is_asserted: true,
        },
        row_for_duration("intro frame at 200x50 (average)", frame, "9 ms", 3),
        Row {
            name: "binary size",
            rust: format!("{:.2} MB", size as f64 / 1_048_576.0),
            python: "n/a",
            budget: "4 MB".to_string(),
            is_met: size < 4 * 1_048_576,
            is_asserted: true,
        },
        row_for_duration("chat frame at 200x50 (average)", chat_frame, "n/a", 3),
        row_for_duration("slowest warm chat index", warm_index, "n/a", 60),
        row_for_duration("slowest of 20 searches", slowest, "n/a (fzf)", 5),
        row_for_duration("slowest warm folder refresh", warm_folders, "n/a", 5),
        row_for_duration("slowest cold folder read", cold_folders, "n/a", 30),
    ];
    print_table(&rows);
    println!("search ran on: {history_source}");
    for row in &rows {
        assert!(row.is_met, "budget missed: {}", row.name);
    }
}
