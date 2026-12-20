mod base;
mod defaults;
mod layers;
mod terminal;
mod ui;

use std::sync::OnceLock;

pub use defaults::fallback_default;

pub const MAX_LIST_ITEMS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKind {
    Color,
    ColorList { min: usize, max: usize },
    Text { max: usize },
    Number { min: f32, max: f32, step: f32 },
    NumberPair { min: f32, max: f32, step: f32 },
    Peaks,
    Choice(&'static [&'static str]),
    Switch,
    Image,
    Glyph,
    GlyphList,
    Layers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub path: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub help: &'static str,
}

pub(super) const fn field(
    path: &'static str,
    label: &'static str,
    kind: FieldKind,
    help: &'static str,
) -> Field {
    Field {
        path,
        label,
        kind,
        help,
    }
}

pub(super) const fn number(min: f32, max: f32, step: f32) -> FieldKind {
    FieldKind::Number { min, max, step }
}

pub(super) const fn gradient(min: usize) -> FieldKind {
    FieldKind::ColorList {
        min,
        max: MAX_LIST_ITEMS,
    }
}

pub fn list_fields() -> &'static [Field] {
    static FIELDS: OnceLock<Vec<Field>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        [
            base::FIELDS,
            ui::TAB_FIELDS,
            ui::GLYPH_FIELDS,
            ui::INTRO_FIELDS,
            ui::OUTRO_FIELDS,
            terminal::FIELDS,
        ]
        .concat()
    })
}

pub fn list_layer_fields(layer_type: &str) -> &'static [Field] {
    match layer_type {
        "sky" => layers::SKY,
        "stars" => layers::STARS,
        "meteors" => layers::METEORS,
        "sun" => layers::SUN,
        "mountains" => layers::MOUNTAINS,
        "horizon" => layers::HORIZON,
        "grid" => layers::GRID,
        "title" => layers::TITLE,
        "image" => layers::IMAGE,
        _ => &[],
    }
}

pub const LAYER_TYPE_NAMES: [&str; 9] = [
    "sky",
    "stars",
    "meteors",
    "sun",
    "mountains",
    "horizon",
    "grid",
    "title",
    "image",
];
