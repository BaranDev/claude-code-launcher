use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use claude_launcher::chats::Chat;
use claude_launcher::features::chat_wrap::look::{ChatLook, build_chat_look};
use claude_launcher::features::loading::{describe_progress, pick_tip, place_loading_box};
use claude_launcher::features::picker::{
    Layout, Picker, header_lines, layout_for, load_header_images, render_picker,
};
use claude_launcher::features::settings_panel::setup_rows::SetupModel;
use claude_launcher::features::settings_panel::{SettingsInput, place_settings_box};
use claude_launcher::settings::Settings;
use claude_launcher::setup::env::SetupEnv;
use claude_launcher::skin::load_builtin_skin;
use claude_launcher::skin::{Skin, SkinEntry};
use claude_launcher::term::input::Input;
use claude_launcher::term::{ColorMode, Painter};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[path = "support/raster.rs"]
mod raster;

use raster::{Fonts, load_fonts, paint_bytes, save_frame};

const COLUMNS: u16 = 112;
const ROWS: u16 = 40;
const SKIN: &str = "synthwave";

const SAMPLE_CHATS: [(&str, &str, &str, i64, &str); 10] = [
    (
        "c01",
        "C:\\Users\\Ada\\code\\garden",
        "add a watering reminder for each bed",
        3,
        "main",
    ),
    (
        "c02",
        "D:\\work\\atlas-api",
        "fix the token refresh race on slow networks",
        25,
        "fix/token-refresh",
    ),
    (
        "c03",
        "D:\\work\\atlas-api",
        "write retry tests for the payment webhook",
        70,
        "main",
    ),
    (
        "c04",
        "C:\\Users\\Ada\\code\\recipes",
        "turn my pancake notes into a printable page",
        180,
        "main",
    ),
    (
        "c05",
        "D:\\work\\atlas-web",
        "make the checkout form work with screen readers",
        300,
        "feat/a11y",
    ),
    (
        "c06",
        "D:\\work\\atlas-web",
        "split the dashboard chart into its own component",
        900,
        "main",
    ),
    (
        "c07",
        "C:\\Users\\Ada\\code\\bike-log",
        "export rides to csv with elevation",
        1500,
        "main",
    ),
    (
        "c08",
        "D:\\work\\atlas-api",
        "add pagination to the invoice list",
        2880,
        "main",
    ),
    (
        "c09",
        "C:\\Users\\Ada\\code\\garden",
        "track frost dates in the planner",
        4320,
        "main",
    ),
    (
        "c10",
        "C:\\Users\\Ada\\code\\bike-log",
        "fix the wrong timezone on imported rides",
        8000,
        "main",
    ),
];

fn make_chat(sample: &(&str, &str, &str, i64, &str), now_ms: i64) -> Chat {
    let (id, dir, title, minutes_ago, branch) = *sample;
    let leaf = dir.rsplit('\\').next().unwrap_or(dir).to_string();
    Chat {
        id: id.to_string(),
        dir: dir.to_string(),
        leaf,
        ts_ms: now_ms - minutes_ago * 60_000,
        title: title.to_string(),
        branch: Some(branch.to_string()),
        model: Some("claude-sonnet-5-5".to_string()),
        size: 64_000,
        count: 14,
        prompts: vec![title.to_string()],
        prompts_lower: vec![title.to_lowercase()],
        transcript: PathBuf::new(),
        ..Chat::default()
    }
}

fn build_sample_chats() -> Vec<Chat> {
    let now_ms = jiff::Timestamp::now().as_millisecond();
    SAMPLE_CHATS
        .iter()
        .map(|sample| make_chat(sample, now_ms))
        .collect()
}

fn key(code: KeyCode) -> Input {
    Input::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn ctrl(letter: char) -> Input {
    Input::Key(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL))
}

fn open_picker(chats: &[Chat], launcher: &Path) -> Picker {
    let mut picker = Picker::new();
    picker.launcher_dir = launcher.to_path_buf();
    picker.update_hits(chats);
    picker
}

fn render_picker_lines(picker: &Picker, chats: &[Chat], skin: &Skin, cache: &Path) -> Vec<String> {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let (images, _) = load_header_images(skin, ColorMode::TrueColor, cache);
    let header = header_lines(
        chats,
        skin,
        &images,
        &painter,
        usize::from(COLUMNS) - 4,
        "Ada",
        15,
        jiff::civil::date(2026, 12, 21),
    );
    let layout = layout_for(usize::from(COLUMNS), usize::from(ROWS), true);
    render_picker(picker, chats, skin, &header, &layout, &painter)
}

fn position_rows(rows: &[String], left: usize, top: usize) -> Vec<u8> {
    rows.iter()
        .enumerate()
        .map(|(offset, row)| format!("\x1b[{};{}H{row}", top + offset + 1, left + 1))
        .collect::<String>()
        .into_bytes()
}

fn build_showcase_settings() -> Settings {
    Settings {
        page_size: 75,
        ..Settings::default()
    }
}

fn build_settings_model(launcher: &Path) -> SetupModel {
    let env = SetupEnv {
        is_windows: cfg!(windows),
        home: launcher.to_path_buf(),
        local_app_data: None,
        search_path: OsString::new(),
        launcher_dir: launcher.to_path_buf(),
        claude_dir: launcher.join(".claude"),
        current_exe: None,
        add_to_path: Box::new(|_| Ok(())),
    };
    SetupModel::open(env, &build_showcase_settings(), false)
}

fn build_skin_entries() -> Vec<SkinEntry> {
    [
        "synthwave",
        "bubblegum",
        "bubblegum-dark",
        "voyage",
        "medieval",
    ]
    .iter()
    .map(|name| SkinEntry {
        name: name.to_string(),
        author: "Claude Launcher".to_string(),
        builtin: true,
        issues: Vec::new(),
    })
    .collect()
}

fn build_settings_box(skin: &Skin, launcher: &Path) -> (usize, usize, Vec<String>) {
    let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
    let settings = build_showcase_settings();
    let model = build_settings_model(launcher);
    let skins = build_skin_entries();
    let input = SettingsInput {
        skins: &skins,
        settings: &settings,
        model: &model,
        active_skin: SKIN,
        colors: &skin.colors,
        painter: &painter,
        message: None,
        new_skin: None,
        is_in_skins: false,
    };
    let placed = place_settings_box(&input, (usize::from(COLUMNS), usize::from(ROWS)), 0);
    (placed.left, placed.top, placed.rows)
}

fn build_loading_box(skin: &Skin) -> (usize, usize, Vec<String>) {
    let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
    let progress = describe_progress(1_240, 1_850);
    let placed = place_loading_box(
        (usize::from(COLUMNS), usize::from(ROWS)),
        &skin.colors,
        &painter,
        &progress,
        pick_tip(Duration::from_secs(0)),
    );
    (placed.left, placed.top, placed.rows)
}

fn load_skin() -> Skin {
    load_builtin_skin(SKIN)
        .expect("unknown built-in skin")
        .expect("built-in skin failed to load")
        .0
}

fn save_scene(name: &str, bytes: &[u8], look: &ChatLook, out: &Path, fonts: &Fonts) {
    let frame = paint_bytes(bytes, look, COLUMNS, ROWS);
    save_frame(&frame, fonts, &out.join(format!("{name}.png")));
}

fn strip_ansi(line: &str) -> String {
    let mut text = String::new();
    let mut is_in_escape = false;
    for ch in line.chars() {
        if ch == '\x1b' {
            is_in_escape = true;
        } else if !is_in_escape {
            text.push(ch);
        } else if ch.is_ascii_alphabetic() {
            is_in_escape = false;
        }
    }
    text
}

struct Scene<'a> {
    chats: &'a [Chat],
    layout: Layout,
    skin: &'a Skin,
    cache: &'a Path,
    picker: Picker,
}

impl Scene<'_> {
    fn render(&self) -> Vec<String> {
        render_picker_lines(&self.picker, self.chats, self.skin, self.cache)
    }

    fn send(&mut self, input: Input) {
        self.picker
            .handle(input, self.chats, &self.layout, Path::new("C:\\Users\\Ada"));
    }

    fn send_ctrl(&mut self, letter: char) {
        self.send(ctrl(letter));
    }

    fn send_key(&mut self, code: KeyCode, times: usize) {
        for _ in 0..times {
            self.send(key(code));
        }
    }

    fn type_text(&mut self, text: &str) {
        for letter in text.chars() {
            self.send(Input::Key(KeyEvent::new(
                KeyCode::Char(letter),
                KeyModifiers::NONE,
            )));
        }
    }

    fn move_to(&mut self, needle: &str) {
        for _ in 0..40 {
            if self
                .render()
                .iter()
                .any(|line| is_selected_line(line, needle))
            {
                return;
            }
            self.send_key(KeyCode::Down, 1);
        }
        panic!("no selected row shows {needle}");
    }

    fn group_marked(&mut self, name: &str) {
        self.send_ctrl('g');
        self.type_text(name);
        self.send_key(KeyCode::Enter, 1);
    }
}

fn is_selected_line(line: &str, needle: &str) -> bool {
    let text = strip_ansi(line);
    text.contains('▶') && text.contains(needle)
}

fn build_organized_scene<'a>(
    chats: &'a [Chat],
    skin: &'a Skin,
    cache: &'a Path,
    launcher: &Path,
) -> Scene<'a> {
    let layout = layout_for(usize::from(COLUMNS), usize::from(ROWS), true);
    let picker = open_picker(chats, launcher);
    let mut scene = Scene {
        chats,
        layout,
        skin,
        cache,
        picker,
    };
    scene.move_to("add a watering");
    scene.send_ctrl('f');
    scene.move_to("make the checkout");
    scene.send_ctrl('f');
    scene.move_to("fix the token refre");
    scene.send_ctrl('g');
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("write retry tests");
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("add pagination");
    scene.send_key(KeyCode::Enter, 1);
    scene.group_marked("Atlas");
    scene.move_to("export rides");
    scene.send_ctrl('g');
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("fix the wrong timez");
    scene.send_key(KeyCode::Enter, 1);
    scene.group_marked("Side projects");
    scene
}

fn main() {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "assets/showcase".to_string()),
    );
    std::fs::create_dir_all(&out).expect("cannot create the output folder");
    let launcher = tempfile::tempdir().expect("cannot make a launcher folder");
    let cache = tempfile::tempdir().expect("cannot make a cache folder");
    let fonts = load_fonts();
    let skin = load_skin();
    let look = build_chat_look(&skin);
    let chats = build_sample_chats();
    let mut scene = build_organized_scene(&chats, &skin, cache.path(), launcher.path());
    scene.move_to("Atlas");
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("fix the token refre");
    let lines = scene.render();
    save_picker(&lines, &look, &out, "chats-favorites-groups", &fonts);
    scene.send_ctrl('d');
    scene.move_to("D:\\work");
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("C:\\Users\\Ada\\code");
    scene.send_key(KeyCode::Enter, 1);
    scene.move_to("D:\\work");
    let lines = scene.render();
    save_picker(&lines, &look, &out, "folder-view", &fonts);
    scene.send_ctrl('d');
    scene.send_key(KeyCode::Backspace, 6);
    scene.type_text("fix");
    let lines = scene.render();
    save_picker(&lines, &look, &out, "search", &fonts);
    let (left, top, rows) = build_loading_box(&skin);
    save_scene(
        "loading-tips",
        &position_rows(&rows, left, top),
        &look,
        &out,
        &fonts,
    );
    let (left, top, rows) = build_settings_box(&skin, launcher.path());
    save_scene(
        "settings",
        &position_rows(&rows, left, top),
        &look,
        &out,
        &fonts,
    );
}

fn save_picker(lines: &[String], look: &ChatLook, out: &Path, name: &str, fonts: &Fonts) {
    save_scene(name, &position_rows(lines, 0, 0), look, out, fonts);
}
