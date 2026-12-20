use super::doc::{EditorDoc, preview_skin};
use crate::features::picker::header_lines;
use crate::scene::{Frame, Scene};
use crate::skin::{Colors, ImageSet};
use crate::term::Painter;
use crate::ui::Line;

const HEADER_ROWS: usize = 8;
const SCENE_ROWS: usize = 8;

pub struct PreviewSize {
    pub width: usize,
    pub height: usize,
}

fn describe_issue_count(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "1 problem in this skin".to_string(),
        _ => format!("{count} problems in this skin"),
    }
}

pub fn build_preview_lines(
    doc: &EditorDoc,
    cache_dir: &std::path::Path,
    painter: &Painter,
    colors: &Colors,
    size: PreviewSize,
) -> Vec<String> {
    let (skin, issues) = preview_skin(doc);
    let mode = painter.color_mode();
    let rows = size.height;
    let (header_images, _) = ImageSet::load_for_header(&skin, mode, 34, HEADER_ROWS, cache_dir);
    let today = jiff::civil::date(2026, 12, 19);
    let mut lines = header_lines(
        &[],
        &skin,
        &header_images,
        painter,
        size.width,
        "Sam",
        14,
        today,
    );
    lines.truncate(rows);
    let scene_rows = rows.saturating_sub(lines.len() + 2).min(SCENE_ROWS);
    if scene_rows > 0 {
        let (images, _) = ImageSet::load(&skin, mode, size.width, scene_rows, cache_dir);
        let scene = Scene::new(&skin, size.width, scene_rows);
        lines.push(Line::new(painter, size.width).finish());
        lines.extend(
            scene
                .render(&skin, &images, &Frame::at(2.0))
                .to_lines(painter),
        );
    }
    let notice = describe_issue_count(issues.len());
    if notice.is_empty() || lines.len() >= rows {
        return lines;
    }
    let mut line = Line::new(painter, size.width);
    line.push(&painter.fg(colors.accent), &notice);
    lines.push(line.finish());
    lines
}
