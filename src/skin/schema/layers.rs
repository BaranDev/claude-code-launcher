use super::{Field, FieldKind, LAYER_TYPE_NAMES, field, gradient, number};

const TYPE: Field = field(
    "type",
    "Layer type",
    FieldKind::Choice(&LAYER_TYPE_NAMES),
    "What the layer draws.",
);

const PARALLAX: Field = field(
    "parallax",
    "Parallax",
    number(0.0, 1.0, 0.01),
    "How much the layer follows the camera in the closing animation. 0 stays fixed, 1 moves fully.",
);

pub(super) const SKY: &[Field] = &[
    TYPE,
    field(
        "colors",
        "Sky colors",
        gradient(1),
        "Colors from the top of the screen down to the horizon.",
    ),
];

pub(super) const STARS: &[Field] = &[
    TYPE,
    field(
        "density",
        "Star density",
        number(0.0, 10.0, 0.1),
        "1 is the usual amount, 2 is twice as many and 0 is none.",
    ),
    field(
        "twinkle",
        "Twinkle",
        number(0.0, 1.0, 0.01),
        "How strongly the stars blink, from steady to strong.",
    ),
    PARALLAX,
];

pub(super) const METEORS: &[Field] = &[
    TYPE,
    field(
        "every_s",
        "Seconds between meteors",
        number(0.1, 3600.0, 0.1),
        "Larger is rarer.",
    ),
    PARALLAX,
    field(
        "trail",
        "Trail color",
        FieldKind::Color,
        "Color the tail of each meteor fades to. The head is white.",
    ),
];

pub(super) const SUN: &[Field] = &[
    TYPE,
    field(
        "size",
        "Sun size",
        number(0.01, 1.0, 0.01),
        "Radius as a fraction of the screen width.",
    ),
    field(
        "stripes",
        "Stripes",
        FieldKind::Switch,
        "Cuts moving stripes into the lower half of a large sun.",
    ),
    field(
        "colors",
        "Sun colors",
        gradient(1),
        "Colors from top to bottom.",
    ),
    field(
        "glow",
        "Glow",
        FieldKind::Color,
        "Color of the soft glow around the sun.",
    ),
];

pub(super) const MOUNTAINS: &[Field] = &[
    TYPE,
    field(
        "peaks",
        "Peaks",
        FieldKind::Peaks,
        "Pairs of position and height. Position runs from 0 at the left edge to 1 at the right edge and height is a fraction of the sky height. Only drawn on screens at least 60 columns wide.",
    ),
    field(
        "color",
        "Mountain color",
        FieldKind::Color,
        "Body color of the mountains.",
    ),
    field(
        "rim",
        "Rim color",
        FieldKind::Color,
        "Color of the bright edge along the top of the ridge.",
    ),
    field(
        "shade",
        "Shade color",
        FieldKind::Color,
        "Color the mountain body darkens to near its base.",
    ),
];

pub(super) const HORIZON: &[Field] = &[
    TYPE,
    field(
        "color",
        "Horizon color",
        FieldKind::Color,
        "Color of the line where the sky meets the floor.",
    ),
    field(
        "pulse",
        "Pulse",
        FieldKind::Switch,
        "Makes the line pulse gently.",
    ),
];

pub(super) const GRID: &[Field] = &[
    TYPE,
    field(
        "color",
        "Grid color",
        FieldKind::Color,
        "Color of the grid lines.",
    ),
    field(
        "floor",
        "Floor colors",
        gradient(1),
        "Floor colors from the horizon down to the bottom.",
    ),
    field(
        "speed",
        "Scroll speed",
        number(0.0, 20.0, 0.1),
        "How fast the grid scrolls toward you. 0 stops it.",
    ),
];

pub(super) const TITLE: &[Field] = &[
    TYPE,
    field(
        "chrome",
        "Letter colors",
        gradient(1),
        "Colors of the pixel letters from top to bottom.",
    ),
];

pub(super) const IMAGE: &[Field] = &[
    TYPE,
    field(
        "file",
        "Picture",
        FieldKind::Image,
        "A PNG inside the skin, at most 2048 by 2048 pixels and 8 MB. Required, a layer without it is skipped.",
    ),
    field(
        "anchor",
        "Anchor",
        FieldKind::Choice(&[
            "top-left",
            "top",
            "top-right",
            "left",
            "center",
            "right",
            "bottom-left",
            "bottom",
            "bottom-right",
        ]),
        "Where the picture sits on the screen.",
    ),
    field(
        "offset",
        "Offset",
        FieldKind::NumberPair {
            min: -10000.0,
            max: 10000.0,
            step: 1.0,
        },
        "Distance in pixels from the anchor as x and y.",
    ),
    field(
        "scale",
        "Scale",
        FieldKind::Choice(&["pixel", "fit", "fill"]),
        "pixel keeps one PNG pixel per screen pixel, fit scales to fit the screen and fill scales to cover it. A number above 0 up to 64 gives a fixed factor.",
    ),
    field(
        "frames",
        "Frames",
        number(1.0, 64.0, 1.0),
        "Animation frames placed side by side in the PNG. 1 means a still picture.",
    ),
    field(
        "fps",
        "Frames per second",
        number(1.0, 60.0, 1.0),
        "Animation speed.",
    ),
    field(
        "scroll",
        "Scroll",
        FieldKind::NumberPair {
            min: -10000.0,
            max: 10000.0,
            step: 1.0,
        },
        "Pixels per second the picture drifts as x and y, for moving clouds and the like.",
    ),
    PARALLAX,
];
