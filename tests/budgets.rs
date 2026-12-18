use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use claude_launcher::chats::load_chats;
use claude_launcher::features::intro::intro_frame;
use claude_launcher::scene::{ImageSet, Scene};
use claude_launcher::search::{Searcher, parse_query};
use claude_launcher::skin::builtin_skin;
use claude_launcher::term::{ColorMode, Painter, detect_caps};

const COLUMNS: usize = 200;
const ROWS: usize = 50;
const FRAME_COUNT: usize = 300;
const SEARCH_COUNT: usize = 20;
const SAMPLE_INTERVAL: Duration = Duration::from_millis(50);
const SAMPLE_SPAN: Duration = Duration::from_secs(3);
const SEARCH_WORDS: [&str; 10] = [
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

struct Row {
    name: &'static str,
    rust: String,
    python: &'static str,
    budget: &'static str,
    is_met: bool,
}

fn binary_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_claude-launcher"))
}

fn measure_first_frame() -> Duration {
    let started = Instant::now();
    let caps = detect_caps(&|name| std::env::var(name).ok(), cfg!(windows));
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

fn find_claude_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let dir = PathBuf::from(home).join(".claude");
    dir.join("history.jsonl").is_file().then_some(dir)
}

fn measure_slowest_search(claude_dir: &Path) -> Duration {
    let chats = load_chats(claude_dir, 50);
    let mut searcher = Searcher::new();
    let mut slowest = Duration::ZERO;
    for index in 0..SEARCH_COUNT {
        let query = parse_query(SEARCH_WORDS[index % SEARCH_WORDS.len()]);
        let started = Instant::now();
        let hits = searcher.search(&chats, &query);
        slowest = slowest.max(started.elapsed());
        assert!(hits.len() <= chats.len());
    }
    slowest
}

#[cfg(windows)]
fn read_memory_kb(pid: u32) -> Option<u64> {
    use std::process::Command;
    let output = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let field = text.trim().rsplit("\",\"").next()?;
    let digits: String = field.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(not(windows))]
fn read_memory_kb(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

struct LaunchResult {
    first_output: Option<Duration>,
    peak_kb: u64,
}

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

fn write_input(writer: &SharedWriter, bytes: &[u8]) {
    let mut guard = writer.lock().unwrap();
    guard.write_all(bytes).unwrap();
    guard.flush().unwrap();
}

fn start_draining(
    mut reader: Box<dyn Read + Send>,
    writer: SharedWriter,
) -> mpsc::Receiver<Instant> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        let mut has_sent = false;
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            if !has_sent {
                has_sent = sender.send(Instant::now()).is_ok();
            }
            let asks_for_cursor = buffer[..count].windows(4).any(|part| part == b"\x1b[6n");
            if asks_for_cursor {
                write_input(&writer, b"\x1b[1;1R");
            }
        }
    });
    receiver
}

fn launch_and_sample() -> LaunchResult {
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
    command.env("CLAUDE_LAUNCHER_NAME", "Budget");
    let started = Instant::now();
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let writer: SharedWriter = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
    let first_output = start_draining(pair.master.try_clone_reader().unwrap(), writer.clone());
    let pid = child.process_id().unwrap();
    let mut peak_kb = 0;
    let mut skipped_intro = false;
    while started.elapsed() < SAMPLE_SPAN {
        peak_kb = peak_kb.max(read_memory_kb(pid).unwrap_or(0));
        if !skipped_intro && started.elapsed() > SAMPLE_SPAN / 2 {
            write_input(&writer, b"x");
            skipped_intro = true;
        }
        thread::sleep(SAMPLE_INTERVAL);
    }
    assert!(
        child.try_wait().unwrap().is_none(),
        "the launcher exited before the sampling ended"
    );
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
        first_output: first_output.try_recv().ok().map(|at| at - started),
        peak_kb,
    }
}

fn format_millis(duration: Duration) -> String {
    format!("{:.2} ms", duration.as_secs_f64() * 1000.0)
}

fn print_table(rows: &[Row]) {
    println!(
        "\n{:<34} {:>12} {:>22} {:>10} {:>5}",
        "metric", "rust", "python (2026-12-17)", "budget", "met"
    );
    for row in rows {
        println!(
            "{:<34} {:>12} {:>22} {:>10} {:>5}",
            row.name,
            row.rust,
            row.python,
            row.budget,
            if row.is_met { "yes" } else { "NO" }
        );
    }
}

#[test]
#[ignore]
fn budgets_are_met() {
    let first_frame = measure_first_frame();
    let frame = measure_average_frame();
    let size = std::fs::metadata(binary_path()).unwrap().len();
    let launch = launch_and_sample();
    let search = find_claude_dir().map(|dir| measure_slowest_search(&dir));
    let peak_mb = launch.peak_kb as f64 / 1024.0;

    let mut rows = vec![
        Row {
            name: "first frame (in process)",
            rust: format_millis(first_frame),
            python: "120 ms (start)",
            budget: "30 ms",
            is_met: first_frame < Duration::from_millis(30),
        },
        Row {
            name: "peak RAM (3 s in a pty)",
            rust: format!("{peak_mb:.1} MB"),
            python: "22 MB + 8 MB fzf",
            budget: "10 MB",
            is_met: peak_mb < 10.0,
        },
        Row {
            name: "intro frame at 200x50 (average)",
            rust: format_millis(frame),
            python: "9 ms",
            budget: "3 ms",
            is_met: frame < Duration::from_millis(3),
        },
        Row {
            name: "binary size",
            rust: format!("{:.2} MB", size as f64 / 1_048_576.0),
            python: "n/a",
            budget: "3 MB",
            is_met: size < 3 * 1_048_576,
        },
    ];
    if let Some(slowest) = search {
        rows.push(Row {
            name: "slowest of 20 searches",
            rust: format_millis(slowest),
            python: "n/a (fzf)",
            budget: "5 ms",
            is_met: slowest < Duration::from_millis(5),
        });
    }
    print_table(&rows);
    println!(
        "first bytes from the binary in a pty: {}",
        launch
            .first_output
            .map_or("none".to_string(), format_millis)
    );
    if search.is_none() {
        println!("search budget skipped: no ~/.claude/history.jsonl");
    }
    for row in &rows {
        assert!(row.is_met, "budget missed: {}", row.name);
    }
}
