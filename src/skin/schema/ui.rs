use super::{Field, FieldKind, field, number};

const MARK: FieldKind = FieldKind::Text { max: 24 };
const LINE: FieldKind = FieldKind::Text { max: 60 };

pub(super) const TAB_FIELDS: &[Field] = &[
    field(
        "tab.working",
        "Working mark",
        MARK,
        "Put before the chat name in the tab title while Claude works.",
    ),
    field(
        "tab.your_turn",
        "Your turn mark",
        MARK,
        "Put before the chat name when Claude waits for you.",
    ),
    field(
        "tab.approval",
        "Approval mark",
        MARK,
        "Put before the tool name when Claude asks to run a tool.",
    ),
    field(
        "tab.question",
        "Question mark",
        MARK,
        "Put before the chat name when Claude asks you a question.",
    ),
    field(
        "tab.error",
        "Error mark",
        MARK,
        "Put before the chat name when a turn ends in an error.",
    ),
    field(
        "tab.separator",
        "Separator",
        FieldKind::Glyph,
        "Sits between the mark and the chat name.",
    ),
    field(
        "tab.progress",
        "Progress ring",
        FieldKind::Switch,
        "Shows the Windows Terminal progress ring on the tab.",
    ),
];

pub(super) const GLYPH_FIELDS: &[Field] = &[
    field(
        "glyphs.spinner",
        "Spinner frames",
        FieldKind::GlyphList,
        "Frames of the sync spinner in the intro, one character each. ASCII mode keeps its own spinner.",
    ),
    field(
        "glyphs.pointer",
        "Row pointer",
        FieldKind::Glyph,
        "Points at the selected row and the goodbye label.",
    ),
    field(
        "glyphs.bar",
        "Project bar",
        FieldKind::Glyph,
        "The bar in front of each chat and the typing cursor.",
    ),
    field(
        "glyphs.scrollbar",
        "Scroll bar",
        FieldKind::Glyph,
        "One cell of the scroll bar.",
    ),
    field(
        "glyphs.prompt",
        "Prompt mark",
        FieldKind::Glyph,
        "Starts the search bar and each prompt line.",
    ),
    field(
        "glyphs.detail",
        "Detail bullet",
        FieldKind::Glyph,
        "Starts each line of the details pane.",
    ),
    field(
        "glyphs.marker",
        "Status marker",
        FieldKind::Glyph,
        "Starts the status line of the intro.",
    ),
    field(
        "glyphs.separator",
        "Separator dot",
        FieldKind::Glyph,
        "Sits between values on one line.",
    ),
    field(
        "glyphs.ok",
        "Good mark",
        FieldKind::Glyph,
        "Marks a feature that works fully.",
    ),
    field(
        "glyphs.fail",
        "Bad mark",
        FieldKind::Glyph,
        "Marks a feature that is unavailable or a skin issue.",
    ),
    field(
        "glyphs.error",
        "Error mark",
        FieldKind::Glyph,
        "Starts an error message in the picker.",
    ),
    field(
        "glyphs.rule",
        "Rule",
        FieldKind::Glyph,
        "The line drawn under headings.",
    ),
    field(
        "glyphs.fill",
        "Bar fill",
        FieldKind::Glyph,
        "A filled cell of the goodbye progress bar.",
    ),
    field(
        "glyphs.empty",
        "Bar empty",
        FieldKind::Glyph,
        "An empty cell of the goodbye progress bar.",
    ),
    field(
        "glyphs.next",
        "Next arrow",
        FieldKind::Glyph,
        "Ends the press any key line and marks the chosen settings row.",
    ),
    field(
        "glyphs.shade_light",
        "Light shade",
        FieldKind::Glyph,
        "First of the three shades before a details heading.",
    ),
    field(
        "glyphs.shade_medium",
        "Medium shade",
        FieldKind::Glyph,
        "Second of the three shades before a details heading.",
    ),
    field(
        "glyphs.shade_dark",
        "Dark shade",
        FieldKind::Glyph,
        "Third of the three shades before a details heading.",
    ),
    field(
        "glyphs.switch_on",
        "Switch on",
        FieldKind::Glyph,
        "Shows a setting that is on, in Unicode mode.",
    ),
    field(
        "glyphs.switch_off",
        "Switch off",
        FieldKind::Glyph,
        "Shows a setting that is off, in Unicode mode.",
    ),
    field(
        "glyphs.switch_half",
        "Switch partly on",
        FieldKind::Glyph,
        "Shows the launcher chats only choice of the tab status setting.",
    ),
    field(
        "glyphs.success",
        "Success mark",
        FieldKind::Glyph,
        "Starts a good news message in the picker.",
    ),
    field(
        "glyphs.up",
        "Up arrow",
        FieldKind::Glyph,
        "Shown in the key hints.",
    ),
    field(
        "glyphs.down",
        "Down arrow",
        FieldKind::Glyph,
        "Shown in the key hints.",
    ),
    field(
        "glyphs.star",
        "Star mark",
        FieldKind::Glyph,
        "Marks a favorite chat or group in the picker.",
    ),
    field(
        "glyphs.folder",
        "Folder mark",
        FieldKind::Glyph,
        "Marks a folder row in the directory view.",
    ),
    field(
        "glyphs.attention",
        "Attention mark",
        FieldKind::Glyph,
        "Stands in front of a pop-up that needs you. The other pop-ups use the success and error marks.",
    ),
];

pub(super) const INTRO_FIELDS: &[Field] = &[
    field(
        "intro.enabled",
        "Play intro",
        FieldKind::Switch,
        "Turns the intro of this skin on or off. It also needs the global animations switch.",
    ),
    field(
        "intro.speed",
        "Intro speed",
        number(0.5, 2.0, 0.1),
        "1 is the usual pace.",
    ),
    field(
        "intro.texts.prompt",
        "Prompt text",
        LINE,
        "Asks for a key press once the intro has played.",
    ),
    field(
        "intro.texts.loading",
        "Loading text",
        LINE,
        "Shown with the spinner while chats load.",
    ),
    field(
        "intro.texts.ready",
        "Ready text",
        LINE,
        "Shown when chats are loaded. {count} is replaced by the number of chats.",
    ),
    field(
        "intro.texts.empty",
        "Empty text",
        LINE,
        "Shown when there are no chats yet.",
    ),
    field(
        "intro.colors.status",
        "Status line colors",
        FieldKind::ColorList { min: 2, max: 2 },
        "Two colors the status line fades between from left to right.",
    ),
    field(
        "intro.colors.greeting",
        "Greeting colors",
        FieldKind::ColorList { min: 2, max: 4 },
        "Two to four colors the greeting fades through from left to right.",
    ),
    field(
        "intro.colors.prompt",
        "Prompt colors",
        FieldKind::ColorList { min: 2, max: 2 },
        "The resting color of the key prompt, then the color it glows to.",
    ),
];

pub(super) const OUTRO_FIELDS: &[Field] = &[
    field(
        "outro.enabled",
        "Play outro",
        FieldKind::Switch,
        "Turns the goodbye animation of this skin on or off. It also needs the global animations switch.",
    ),
    field(
        "outro.speed",
        "Outro speed",
        number(0.5, 2.0, 0.1),
        "1 is the usual pace.",
    ),
    field(
        "outro.texts.resuming",
        "Resuming label",
        LINE,
        "Shown above the chat title when a chat is resumed.",
    ),
    field(
        "outro.texts.new_chat",
        "New chat label",
        LINE,
        "Shown above the folder when a new chat starts.",
    ),
];
