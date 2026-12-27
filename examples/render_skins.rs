use std::path::{Path, PathBuf};

use claude_launcher::account::limits::{LimitWindow, UsageLimits};
use claude_launcher::chats::Chat;
use claude_launcher::features::chat_tabs::bar::paint_bar;
use claude_launcher::features::chat_tabs::host::TabHost;
use claude_launcher::features::chat_wrap::look::build_chat_look;
use claude_launcher::features::picker::{
    LimitsView, Picker, header_lines_with_limits, load_header_images, render_picker,
};
use claude_launcher::skin::Skin;
use claude_launcher::skin::load_builtin_skin;
use claude_launcher::term::{ColorMode, Painter};
use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;

#[path = "support/raster.rs"]
mod raster;

use raster::{load_fonts, paint_bytes, save_frame};

const COLUMNS: u16 = 112;
const ROWS: u16 = 34;

const SAMPLE_CHATS: [(&str, &str, i64, &str, &str); 6] = [
    (
        "weather-app",
        "add a dark mode toggle to the settings page",
        4,
        "main",
        "claude-opus-5-5",
    ),
    (
        "portfolio",
        "make the hero section load faster on phones",
        52,
        "redesign",
        "claude-sonnet-5-5",
    ),
    (
        "api-server",
        "why does the login test fail only on CI",
        190,
        "fix/auth-ci",
        "claude-opus-5-5",
    ),
    (
        "game-jam",
        "turn the jump into a double jump with coyote time",
        1500,
        "main",
        "claude-sonnet-5-5",
    ),
    (
        "notes",
        "summarize this week's meeting notes into a checklist",
        4200,
        "main",
        "claude-haiku-5-5",
    ),
    (
        "weather-app",
        "write tests for the forecast parser",
        9000,
        "main",
        "claude-opus-5-5",
    ),
];

const CHAT_LINES: [&str; 20] = [
    "\x1b[48;2;50;50;50m > add a dark mode toggle to the settings page \x1b[K\x1b[0m",
    "",
    "\x1b[1m●\x1b[0m I'll add the toggle and connect it to the theme store.",
    "",
    "\x1b[1m●\x1b[0m \x1b[1mUpdate\x1b[0m(src/settings/Settings.tsx)",
    "  \x1b[90m└\x1b[0m  Updated \x1b[1msrc/settings/Settings.tsx\x1b[0m with 3 additions and 1 removal",
    "      \x1b[90m12\x1b[0m \x1b[32m+  const [isDark, setDark] = useTheme();\x1b[0m",
    "      \x1b[90m13\x1b[0m \x1b[32m+  <Switch label=\"Dark mode\" checked={isDark}\x1b[0m",
    "      \x1b[90m14\x1b[0m \x1b[32m+          onChange={setDark} />\x1b[0m",
    "      \x1b[90m15\x1b[0m \x1b[31m-  <p>The theme follows your system</p>\x1b[0m",
    "",
    "\x1b[1m●\x1b[0m \x1b[1mBash\x1b[0m(npm test -- settings)",
    "  \x1b[90m└\x1b[0m  \x1b[32mPASS\x1b[0m src/settings/Settings.test.tsx (12 tests)",
    "",
    "\x1b[1m●\x1b[0m Done. The toggle is saved, and it starts from your system theme.",
    "",
    "\x1b[90m────────────────────────────────────────────────────────────────────────────────────────────────────────────────\x1b[0m",
    "> \x1b[7m \x1b[0m",
    "\x1b[90m────────────────────────────────────────────────────────────────────────────────────────────────────────────────\x1b[0m",
    "  \x1b[90m? for shortcuts\x1b[0m",
];

fn make_chat(index: usize, sample: &(&str, &str, i64, &str, &str), now_ms: i64) -> Chat {
    let (folder, prompt, minutes_ago, branch, model) = *sample;
    Chat {
        id: format!("sample-{index}"),
        dir: format!("D:\\code\\{folder}"),
        leaf: folder.to_string(),
        ts_ms: now_ms - minutes_ago * 60_000,
        title: prompt.to_string(),
        branch: Some(branch.to_string()),
        model: Some(model.to_string()),
        size: 48_000 + index as u64 * 9_000,
        count: 12 + index * 5,
        prompts: vec![prompt.to_string()],
        prompts_lower: vec![prompt.to_lowercase()],
        transcript: PathBuf::new(),
        ..Chat::default()
    }
}

fn build_limits(today: Date) -> LimitsView {
    let build_window = |used_percent, days: i64, hour| {
        let day = today.saturating_add(days.days());
        let resets = day.at(hour, 20, 0, 0).to_zoned(TimeZone::system());
        LimitWindow {
            used_percent,
            resets_ms: resets.ok().map(|at| at.timestamp().as_millisecond()),
        }
    };
    LimitsView {
        limits: UsageLimits {
            five_hour: Some(build_window(34, 0, 17)),
            seven_day: Some(build_window(41, 3, 9)),
        },
        is_manager: true,
        chats_bytes: 52_000_000,
        ..LimitsView::default()
    }
}

fn render_tab_row(skin: &Skin, painter: Painter) -> String {
    let mut tabs = TabHost::new(Path::new(""), skin, painter);
    tabs.companion = Some(skin.companion.clone());
    let face = tabs.build_companion_face(false);
    let view = tabs.view_bar(true, &face, "");
    paint_bar(&view, usize::from(COLUMNS), &skin.colors, &painter).text
}

fn render_picker_bytes(skin: &Skin, chats: &[Chat], cache: &Path) -> Vec<u8> {
    let today = jiff::Zoned::now().date();
    let painter = Painter::new(ColorMode::TrueColor, true);
    let (images, _) = load_header_images(skin, ColorMode::TrueColor, cache);
    let header = header_lines_with_limits(
        chats,
        skin,
        &images,
        &painter,
        usize::from(COLUMNS) - 6,
        "Ada",
        15,
        today,
        &build_limits(today),
    );
    let mut picker = Picker::new();
    picker.is_manager = true;
    picker.has_saved_tabs = true;
    picker.update_hits(chats);
    let size = (usize::from(COLUMNS), usize::from(ROWS) - 1);
    let layout = picker.find_layout(size, true);
    let rows = render_picker(&picker, chats, skin, &header, &layout, &painter);
    std::iter::once(render_tab_row(skin, painter))
        .chain(rows)
        .enumerate()
        .map(|(row, line)| format!("\x1b[{};1H{line}", row + 1))
        .collect::<String>()
        .into_bytes()
}

fn main() {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "assets/skins".to_string()),
    );
    std::fs::create_dir_all(&out).expect("cannot create the output folder");
    let cache = tempfile::tempdir().expect("cannot make a cache folder");
    let fonts = load_fonts();
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let chats: Vec<Chat> = SAMPLE_CHATS
        .iter()
        .enumerate()
        .map(|(index, sample)| make_chat(index, sample, now_ms))
        .collect();
    for name in [
        "synthwave",
        "bubblegum",
        "bubblegum-dark",
        "voyage",
        "medieval",
    ] {
        let (skin, _) = load_builtin_skin(name)
            .expect("unknown built-in skin")
            .expect("built-in skin failed to load");
        let look = build_chat_look(&skin);
        let picker = paint_bytes(
            &render_picker_bytes(&skin, &chats, cache.path()),
            &look,
            COLUMNS,
            ROWS,
        );
        save_frame(&picker, &fonts, &out.join(format!("{name}-picker.png")));
        let chat = paint_bytes(CHAT_LINES.join("\r\n").as_bytes(), &look, COLUMNS, 22);
        save_frame(&chat, &fonts, &out.join(format!("{name}-chat.png")));
    }
}
