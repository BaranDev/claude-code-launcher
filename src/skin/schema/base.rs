use super::{Field, FieldKind, field, number};

const TEXT_SHORT: FieldKind = FieldKind::Text { max: 40 };
const TEXT_LINE: FieldKind = FieldKind::Text { max: 60 };
const FILE_NAME: FieldKind = FieldKind::Image;

pub(super) const FIELDS: &[Field] = &[
    field(
        "name",
        "Skin name",
        TEXT_SHORT,
        "Shown in the skins list of the settings panel.",
    ),
    field(
        "author",
        "Author",
        TEXT_SHORT,
        "Who made the skin. May be empty.",
    ),
    field(
        "format",
        "Format version",
        number(1.0, 2.0, 1.0),
        "Version of the skin file format. Files written by the launcher carry 2.",
    ),
    field(
        "colors.background",
        "Background",
        FieldKind::Color,
        "Terminal background behind everything.",
    ),
    field("colors.text", "Text", FieldKind::Color, "Normal text."),
    field(
        "colors.dim",
        "Dim text",
        FieldKind::Color,
        "Quiet text such as hints, counts and secondary info.",
    ),
    field(
        "colors.accent",
        "Accent",
        FieldKind::Color,
        "Highlight for matched letters, the prompt and small marks.",
    ),
    field(
        "colors.highlight_bg",
        "Selected row",
        FieldKind::Color,
        "Background of the selected row in the chat list.",
    ),
    field(
        "colors.border_list",
        "List frame",
        FieldKind::Color,
        "Frame color of the chat list.",
    ),
    field(
        "colors.border_search",
        "Search frame",
        FieldKind::Color,
        "Frame color of the search bar.",
    ),
    field(
        "colors.border_details",
        "Details frame",
        FieldKind::Color,
        "Frame color of the details pane.",
    ),
    field(
        "colors.border_footer",
        "Footer frame",
        FieldKind::Color,
        "Frame color of the footer.",
    ),
    field(
        "colors.label",
        "Panel titles",
        FieldKind::Color,
        "Color of panel titles such as DETAILS.",
    ),
    field(
        "colors.pointer",
        "Pointer",
        FieldKind::Color,
        "The arrow in front of the selected row.",
    ),
    field(
        "colors.scrollbar",
        "Scroll bar",
        FieldKind::Color,
        "The scroll bar of the chat list.",
    ),
    field(
        "colors.ghost",
        "Ghost text",
        FieldKind::Color,
        "The faint example text in an empty search bar.",
    ),
    field(
        "colors.shadow",
        "Shadow",
        FieldKind::Color,
        "Dark color of drop shadows behind the title letters and the logo disc.",
    ),
    field(
        "colors.neon",
        "Neon gradient",
        super::gradient(1),
        "Gradient from top to bottom for the logo and for rules. An empty list is ignored.",
    ),
    field(
        "colors.project",
        "Project colors",
        super::gradient(1),
        "Colors of the bar in front of each chat. Chats from one folder share a color.",
    ),
    field(
        "colors.age",
        "Age colors",
        FieldKind::ColorList { min: 4, max: 4 },
        "Exactly four colors for how recent a chat is. Under an hour, under a day, under a week, older.",
    ),
    field(
        "text.title",
        "Title",
        FieldKind::Text { max: 24 },
        "The big title. May hold one line break for a two line title, and the limit counts each line. The pixel font draws letters A to Z, digits and a few marks, and lowercase is drawn as capitals.",
    ),
    field(
        "text.title_image",
        "Title picture",
        FILE_NAME,
        "A PNG drawn instead of the pixel font title.",
    ),
    field(
        "text.brand",
        "Brand line",
        FieldKind::Text { max: 10 },
        "Small signature next to the logo. The goodbye screen clips it to 10 characters.",
    ),
    field(
        "text.greeting_morning",
        "Morning greeting",
        TEXT_LINE,
        "From 5 in the morning until noon. {name} is replaced by your name.",
    ),
    field(
        "text.greeting_afternoon",
        "Afternoon greeting",
        TEXT_LINE,
        "From noon until 5 in the afternoon. {name} is replaced by your name.",
    ),
    field(
        "text.greeting_evening",
        "Evening greeting",
        TEXT_LINE,
        "From 5 in the afternoon until 10 at night. {name} is replaced by your name.",
    ),
    field(
        "text.greeting_night",
        "Night greeting",
        TEXT_LINE,
        "The rest of the day. {name} is replaced by your name.",
    ),
    field(
        "logo.file",
        "Logo picture",
        FILE_NAME,
        "A PNG shrunk to fit the size. Empty means no logo.",
    ),
    field(
        "logo.size",
        "Logo size",
        number(1.0, 20.0, 1.0),
        "Longest side in pixels.",
    ),
    field(
        "logo.tint",
        "Logo tint",
        FieldKind::Choice(&["neon", "none"]),
        "neon paints the logo with the neon gradient, none keeps the colors of the PNG.",
    ),
    field(
        "logo.shadow",
        "Logo shadow",
        FieldKind::Switch,
        "Draws a soft dark disc behind the logo in the intro.",
    ),
    field(
        "header.image",
        "Header picture",
        FILE_NAME,
        "A PNG shown in the header instead of the small scene.",
    ),
    field(
        "scene.horizon",
        "Horizon",
        number(0.0, 1.0, 0.01),
        "Where the sky ends and the floor starts, from 0 at the top to 1 at the bottom.",
    ),
    field(
        "layer",
        "Scene layers",
        FieldKind::Layers,
        "Layers drawn in order from back to front. At most 32 are used, and every type has its own fields.",
    ),
];
