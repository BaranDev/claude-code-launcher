use std::collections::BTreeSet;

use toml::Value;

use super::schema::LAYER_TYPE_NAMES;
use super::{BUILTIN_SKIN_TOML, layer_keys, list_fields, list_layer_fields, render_reference};

pub(super) const FULL_SAMPLE: &str = r##"
name = "Sample"
author = "Tester"
format = 2

[colors]
background = "#000001"
text = "#000002"
dim = "#000003"
accent = "#000004"
highlight_bg = "#000005"
border_list = "#000006"
border_search = "#000007"
border_details = "#000008"
border_footer = "#000009"
label = "#00000A"
pointer = "#00000B"
scrollbar = "#00000C"
ghost = "#00000D"
shadow = "#00000E"
neon = ["#111111", "#222222"]
project = ["#111111", "#222222"]
age = ["#111111", "#222222", "#333333", "#444444"]

[notifications]
background = "#000021"
text = "#000022"
dim = "#000023"
done = "#000024"
problem = "#000025"
attention = ["#000026", "#000027"]
corners = ["a", "b", "c", "d"]
top = ["-", "="]
bottom = ["-"]
sides = ["|"]
picture = "popup.png"
picture_frames = 2

[text]
title = "TWO\nLINES"
title_image = "title.png"
brand = "Brand"
greeting_morning = "morning"
greeting_afternoon = "afternoon"
greeting_evening = "evening"
greeting_night = "night"

[logo]
file = "logo.png"
size = 8
tint = "none"
shadow = false

[header]
image = "header.png"

[scene]
horizon = 0.5

[tab]
working = "~"
your_turn = "!"
approval = "! ok"
question = "? q"
error = "x err"
separator = "-"
progress = false

[glyphs]
spinner = ["a", "b"]
pointer = ">"
bar = "|"
scrollbar = "|"
prompt = ">"
detail = ">"
marker = "*"
separator = "-"
ok = "+"
fail = "x"
error = "x"
rule = "="
fill = "#"
empty = "."
next = ">"
shade_light = "."
shade_medium = ":"
shade_dark = "#"
switch_on = "+"
switch_off = "-"
switch_half = "~"
success = "+"
up = "^"
down = "v"
star = "*"
folder = "+"
attention = "!"

[intro]
enabled = true
speed = 1.5

[intro.texts]
prompt = "go"
loading = "wait"
ready = "{count} ready"
empty = "none"

[intro.colors]
status = ["#000011", "#000012"]
greeting = ["#000013", "#000014", "#000015"]
prompt = ["#000016", "#000017"]

[outro]
enabled = true
speed = 1.5

[outro.texts]
resuming = "back"
new_chat = "new"

[terminal]
icon = "icon.png"
background = "bg.png"
background_opacity = 0.2
opacity = 80
acrylic = false
font = "Consolas"
font_size = 12

[terminal.scheme]
background = "#000001"
foreground = "#000002"
cursor = "#000003"
selection = "#000004"
black = "#000005"
red = "#000006"
green = "#000007"
yellow = "#000008"
blue = "#000009"
purple = "#00000A"
cyan = "#00000B"
white = "#00000C"
bright_black = "#00000D"
bright_red = "#00000E"
bright_green = "#00000F"
bright_yellow = "#000010"
bright_blue = "#000011"
bright_purple = "#000012"
bright_cyan = "#000013"
bright_white = "#000014"

[[layer]]
type = "sky"
colors = ["#111111"]

[[layer]]
type = "stars"
density = 1.0
twinkle = 0.5
parallax = 0.3

[[layer]]
type = "meteors"
every_s = 2.0
parallax = 0.3
trail = "#333333"

[[layer]]
type = "sun"
size = 0.1
stripes = true
colors = ["#111111"]
glow = "#222222"

[[layer]]
type = "mountains"
peaks = [[0.1, 0.2]]
color = "#111111"
rim = "#222222"
shade = "#333333"

[[layer]]
type = "horizon"
color = "#111111"
pulse = true

[[layer]]
type = "grid"
color = "#111111"
floor = ["#222222"]
speed = 1.0

[[layer]]
type = "title"
chrome = ["#111111"]

[[layer]]
type = "image"
file = "ship.png"
anchor = "bottom-left"
offset = [2, 0]
scale = "pixel"
frames = 4
fps = 8
scroll = [0.0, 0.0]
parallax = 1.0
"##;

fn collect_leaf_paths(value: &Value, parent: &str, found: &mut BTreeSet<String>) {
    let Some(table) = value.as_table() else {
        return;
    };
    for (key, child) in table {
        let path = match parent.is_empty() {
            true => key.clone(),
            false => format!("{parent}.{key}"),
        };
        match (key.as_str(), child) {
            ("images", _) => {}
            ("layer", Value::Array(layers)) => collect_layer_paths(layers, found),
            (_, Value::Table(_)) => collect_leaf_paths(child, &path, found),
            _ => {
                found.insert(path);
            }
        }
    }
}

fn collect_layer_paths(layers: &[Value], found: &mut BTreeSet<String>) {
    found.insert("layer".to_string());
    for layer in layers {
        let layer_type = layer["type"].as_str().unwrap();
        for key in layer.as_table().unwrap().keys() {
            found.insert(format!("layer.{layer_type}.{key}"));
        }
    }
}

fn list_schema_paths() -> BTreeSet<String> {
    let mut paths: BTreeSet<String> = list_fields()
        .iter()
        .map(|field| field.path.to_string())
        .collect();
    for layer_type in LAYER_TYPE_NAMES {
        for field in list_layer_fields(layer_type) {
            paths.insert(format!("layer.{layer_type}.{}", field.path));
        }
    }
    paths
}

fn parse_value(text: &str) -> Value {
    Value::Table(text.parse::<toml::Table>().unwrap())
}

#[test]
fn every_default_key_has_a_field() {
    let schema = list_schema_paths();
    for text in [BUILTIN_SKIN_TOML, FULL_SAMPLE] {
        let mut found = BTreeSet::new();
        collect_leaf_paths(&parse_value(text), "", &mut found);
        let missing: Vec<&String> = found.difference(&schema).collect();
        assert!(missing.is_empty(), "keys without a field {missing:?}");
    }
}

#[test]
fn every_field_exists_in_the_full_sample() {
    let mut found = BTreeSet::new();
    collect_leaf_paths(&parse_value(FULL_SAMPLE), "", &mut found);
    let extra: Vec<String> = list_schema_paths().difference(&found).cloned().collect();
    assert!(extra.is_empty(), "fields the sample lacks {extra:?}");
}

#[test]
fn field_paths_are_unique_and_layer_types_match_the_loader() {
    let all: Vec<String> = list_fields().iter().map(|f| f.path.to_string()).collect();
    assert_eq!(all.len(), all.iter().collect::<BTreeSet<_>>().len());
    for layer_type in LAYER_TYPE_NAMES {
        assert!(!list_layer_fields(layer_type).is_empty(), "{layer_type}");
    }
    assert!(list_layer_fields("nonsense").is_empty());
}

#[test]
fn reference_mentions_every_field_and_follows_prose_rules() {
    let reference = render_reference();
    for field in list_fields() {
        assert!(
            reference.contains(&format!("`{}`", field.path)),
            "{}",
            field.path
        );
    }
    for layer_type in LAYER_TYPE_NAMES {
        assert!(reference.contains(&format!("## Layer type `{layer_type}`")));
        for field in list_layer_fields(layer_type) {
            assert!(reference.contains(&format!("- `{}`", field.path)));
        }
    }
    for line in reference.lines() {
        let prose: String = line
            .split('`')
            .enumerate()
            .filter(|(index, _)| index % 2 == 0)
            .map(|(_, part)| part)
            .collect();
        for banned in ['\u{2014}', ';', ':'] {
            assert!(!prose.contains(banned), "{banned:?} in {line}");
        }
    }
}

#[test]
fn reference_shows_defaults_from_the_builtin_skin() {
    let reference = render_reference();
    assert!(reference.contains("Default `\"#1A1528\"`"));
    assert!(reference.contains("Default `0.62`"));
    assert!(reference.contains("Default `\"Cascadia Code\"`"));
}

#[test]
fn layer_fields_match_the_loader_known_keys() {
    for layer_type in LAYER_TYPE_NAMES {
        let mut from_schema: Vec<&str> = list_layer_fields(layer_type)
            .iter()
            .map(|field| field.path)
            .collect();
        let mut from_loader: Vec<&str> = layer_keys(layer_type).to_vec();
        from_schema.sort_unstable();
        from_loader.sort_unstable();
        assert_eq!(from_schema, from_loader, "{layer_type}");
    }
}

fn list_section_fields(section: &str) -> Vec<String> {
    let prefix = format!("{section}.");
    let mut found: Vec<String> = list_fields()
        .iter()
        .filter_map(|field| field.path.strip_prefix(&prefix))
        .map(str::to_string)
        .collect();
    found.sort_unstable();
    found
}

fn sort_keys(keys: &[&str], prefix: &str) -> Vec<String> {
    let mut sorted: Vec<String> = keys.iter().map(|key| format!("{prefix}{key}")).collect();
    sorted.sort_unstable();
    sorted
}

#[test]
fn section_fields_match_the_loader_known_keys() {
    use super::notification::NOTIFICATION_KEYS;
    use super::sections::*;
    assert_eq!(list_section_fields("tab"), sort_keys(TAB_KEYS, ""));
    assert_eq!(list_section_fields("glyphs"), sort_keys(GLYPH_KEYS, ""));
    assert_eq!(
        list_section_fields("notifications"),
        sort_keys(NOTIFICATION_KEYS, "")
    );
    let mut intro = sort_keys(&MOTION_KEYS[..2], "");
    intro.extend(sort_keys(INTRO_TEXT_KEYS, "texts."));
    intro.extend(sort_keys(INTRO_COLOR_KEYS, "colors."));
    intro.sort_unstable();
    assert_eq!(list_section_fields("intro"), intro);
    let mut outro = sort_keys(&MOTION_KEYS[..2], "");
    outro.extend(sort_keys(OUTRO_TEXT_KEYS, "texts."));
    outro.sort_unstable();
    assert_eq!(list_section_fields("outro"), outro);
    let mut terminal = sort_keys(&TERMINAL_KEYS[..7], "");
    terminal.extend(sort_keys(SCHEME_KEYS, "scheme."));
    terminal.sort_unstable();
    assert_eq!(list_section_fields("terminal"), terminal);
}
