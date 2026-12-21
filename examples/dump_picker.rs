use claude_launcher::chats::index::{IndexProgress, load_indexed_chats};
use claude_launcher::features::picker::{
    Picker, header_lines, layout_for, load_header_images, render_picker,
};
use claude_launcher::skin::builtin_skin;
use claude_launcher::term::{ColorMode, Painter};

fn parse_number(text: &str) -> usize {
    text.parse().expect("columns and rows must be numbers")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (path, width, rows, query) = match args.as_slice() {
        [_, path] => (path, 172, 50, None),
        [_, path, width, rows] => (path, parse_number(width), parse_number(rows), None),
        [_, path, width, rows, query] => (
            path,
            parse_number(width),
            parse_number(rows),
            Some(query.clone()),
        ),
        _ => {
            eprintln!("usage: dump_picker <out.txt> [columns rows [query]]");
            std::process::exit(2);
        }
    };
    let home = std::env::home_dir().expect("cannot find the home folder");
    let skin = builtin_skin();
    let painter = Painter::new(ColorMode::TrueColor, true);
    let cache_dir = std::env::temp_dir().join("claude-launcher-dump-cache");
    let chats = load_indexed_chats(&home.join(".claude"), &cache_dir, &IndexProgress::default());
    let (images, _issues) = load_header_images(&skin, ColorMode::TrueColor, &cache_dir);
    let name = std::env::var("CLAUDE_LAUNCHER_NAME")
        .or_else(|_| std::env::var("USERNAME"))
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let now = jiff::Zoned::now();
    let mut picker = Picker::new();
    if let Some(query) = query {
        picker.cursor = query.chars().count();
        picker.query = query;
    }
    picker.update_hits(&chats);
    let header = header_lines(
        &chats,
        &skin,
        &images,
        &painter,
        width.saturating_sub(4),
        &name,
        now.hour() as u8,
        now.date(),
    );
    let layout = layout_for(width, rows, !chats.is_empty());
    let lines = render_picker(&picker, &chats, &skin, &header, &layout, &painter);
    std::fs::write(path, lines.join("\n")).expect("cannot write the output file");
}
