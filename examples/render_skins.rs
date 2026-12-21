use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use claude_launcher::chats::Chat;
use claude_launcher::color::{Rgb, mix};
use claude_launcher::features::chat_wrap::look::{ChatLook, build_backdrop, build_chat_look};
use claude_launcher::features::chat_wrap::render::{Frame, paint_frame};
use claude_launcher::features::chat_wrap::screen::ChatScreen;
use claude_launcher::features::picker::{
    Picker, header_lines, layout_for, load_header_images, render_picker,
};
use claude_launcher::skin::Skin;
use claude_launcher::skin::load_builtin_skin;
use claude_launcher::term::{ColorMode, Painter};
use fontdue::{Font, FontSettings};

const COLUMNS: u16 = 112;
const ROWS: u16 = 34;
const CELL_WIDTH: usize = 10;
const CELL_HEIGHT: usize = 20;
const FONT_SIZE: f32 = 16.0;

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
    "\x1b[100m\x1b[97m > add a dark mode toggle to the settings page \x1b[K\x1b[0m",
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

struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize) -> Picture {
        Picture {
            width,
            height,
            rgb: vec![0; width * height * 3],
        }
    }

    fn put(&mut self, x: usize, y: usize, color: Rgb) {
        let start = (y * self.width + x) * 3;
        self.rgb[start..start + 3].copy_from_slice(&[color.0, color.1, color.2]);
    }

    fn get(&self, x: usize, y: usize) -> Rgb {
        let start = (y * self.width + x) * 3;
        Rgb(self.rgb[start], self.rgb[start + 1], self.rgb[start + 2])
    }

    fn fill(&mut self, left: usize, top: usize, height: usize, color: Rgb) {
        for y in top..top + height {
            for x in left..left + CELL_WIDTH {
                self.put(x, y, color);
            }
        }
    }
}

fn load_font() -> Font {
    let bytes = std::fs::read("C:\\Windows\\Fonts\\CascadiaMono.ttf")
        .or_else(|_| std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"))
        .expect("no monospace font found");
    Font::from_bytes(bytes, FontSettings::default()).expect("cannot parse the font")
}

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
    }
}

fn render_picker_bytes(skin: &Skin, chats: &[Chat], cache: &Path) -> Vec<u8> {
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
    let mut picker = Picker::new();
    picker.update_hits(chats);
    render_picker(&picker, chats, skin, &header, &layout, &painter)
        .iter()
        .enumerate()
        .map(|(row, line)| format!("\x1b[{};1H{line}", row + 1))
        .collect::<String>()
        .into_bytes()
}

fn paint_screen(bytes: &[u8], look: &ChatLook, rows: u16) -> Frame {
    let mut screen = ChatScreen::new(COLUMNS, rows);
    screen.feed(bytes);
    paint_frame(&screen, look, &build_backdrop(look, COLUMNS, rows))
}

fn draw_glyph(
    picture: &mut Picture,
    font: &Font,
    glyph: char,
    left: usize,
    top: usize,
    color: Rgb,
) {
    if font.lookup_glyph_index(glyph) == 0 {
        return;
    }
    let ascent = font
        .horizontal_line_metrics(FONT_SIZE)
        .map_or(FONT_SIZE, |metrics| metrics.ascent);
    let (metrics, coverage) = font.rasterize(glyph, FONT_SIZE);
    let baseline = top as i32 + ascent.round() as i32 + 1;
    for row in 0..metrics.height {
        for column in 0..metrics.width {
            let x = left as i32 + metrics.xmin + column as i32;
            let y = baseline - metrics.ymin - metrics.height as i32 + row as i32;
            let is_outside =
                x < 0 || y < 0 || x as usize >= picture.width || y as usize >= picture.height;
            if is_outside {
                continue;
            }
            let alpha = f32::from(coverage[row * metrics.width + column]) / 255.0;
            let blended = mix(picture.get(x as usize, y as usize), color, alpha);
            picture.put(x as usize, y as usize, blended);
        }
    }
}

fn draw_cell(picture: &mut Picture, font: &Font, text: &str, fg: Rgb, bg: Rgb, at: (usize, usize)) {
    let (left, top) = at;
    let half = CELL_HEIGHT / 2;
    match text {
        "▀" => {
            picture.fill(left, top, half, fg);
            picture.fill(left, top + half, half, bg);
        }
        "▄" => {
            picture.fill(left, top, half, bg);
            picture.fill(left, top + half, half, fg);
        }
        "█" => picture.fill(left, top, CELL_HEIGHT, fg),
        _ => {
            picture.fill(left, top, CELL_HEIGHT, bg);
            for glyph in text.chars() {
                draw_glyph(picture, font, glyph, left, top, fg);
            }
        }
    }
}

fn rasterize(frame: &Frame, font: &Font) -> Picture {
    let columns = usize::from(frame.cols);
    let mut picture = Picture::new(columns * CELL_WIDTH, usize::from(frame.rows) * CELL_HEIGHT);
    for (index, cell) in frame.cells.iter().enumerate() {
        let at = (
            (index % columns) * CELL_WIDTH,
            (index / columns) * CELL_HEIGHT,
        );
        draw_cell(&mut picture, font, &cell.text, cell.fg, cell.bg, at);
    }
    picture
}

fn save_png(picture: &Picture, path: &Path) {
    let file = BufWriter::new(File::create(path).expect("cannot create the output file"));
    let mut encoder = png::Encoder::new(file, picture.width as u32, picture.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("cannot write the PNG header");
    writer
        .write_image_data(&picture.rgb)
        .expect("cannot write the PNG data");
    let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
    println!("{} {} KB", path.display(), size / 1024);
}

fn main() {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "assets/skins".to_string()),
    );
    std::fs::create_dir_all(&out).expect("cannot create the output folder");
    let cache = tempfile::tempdir().expect("cannot make a cache folder");
    let font = load_font();
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let chats: Vec<Chat> = SAMPLE_CHATS
        .iter()
        .enumerate()
        .map(|(index, sample)| make_chat(index, sample, now_ms))
        .collect();
    for name in ["synthwave", "bubblegum", "voyage"] {
        let (skin, _) = load_builtin_skin(name)
            .expect("unknown built-in skin")
            .expect("built-in skin failed to load");
        let look = build_chat_look(&skin);
        let picker = paint_screen(
            &render_picker_bytes(&skin, &chats, cache.path()),
            &look,
            ROWS,
        );
        save_png(
            &rasterize(&picker, &font),
            &out.join(format!("{name}-picker.png")),
        );
        let chat = paint_screen(CHAT_LINES.join("\r\n").as_bytes(), &look, 22);
        save_png(
            &rasterize(&chat, &font),
            &out.join(format!("{name}-chat.png")),
        );
    }
}
