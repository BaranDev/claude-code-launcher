use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::color::Rgb;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TabMarks {
    pub working: String,
    pub your_turn: String,
    pub approval: String,
    pub question: String,
    pub error: String,
    pub separator: String,
    pub progress: bool,
}

impl Default for TabMarks {
    fn default() -> TabMarks {
        TabMarks {
            working: String::new(),
            your_turn: "!".to_string(),
            approval: "! approve".to_string(),
            question: "! question".to_string(),
            error: "! error".to_string(),
            separator: "·".to_string(),
            progress: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Companion {
    pub name: String,
    pub awake: String,
    pub asleep: String,
    pub happy: String,
    pub working: Vec<String>,
    pub needs_you: Vec<String>,
}

impl Default for Companion {
    fn default() -> Companion {
        let frames = |faces: &[&str]| faces.iter().map(ToString::to_string).collect();
        Companion {
            name: "Vex".to_string(),
            awake: " =^o.o^= ".to_string(),
            asleep: " =^-.-^=z".to_string(),
            happy: " =^w.w^= ".to_string(),
            working: frames(&[" =^o.o^=_", " =^o.o^=-", " =^-.-^=_", " =^o.o^=-"]),
            needs_you: frames(&[" =^O.O^=!", "\\=^O.O^=/"]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Glyphs {
    pub spinner: Vec<String>,
    pub pointer: String,
    pub bar: String,
    pub scrollbar: String,
    pub prompt: String,
    pub detail: String,
    pub marker: String,
    pub separator: String,
    pub ok: String,
    pub fail: String,
    pub error: String,
    pub rule: String,
    pub fill: String,
    pub empty: String,
    pub next: String,
    pub shade_light: String,
    pub shade_medium: String,
    pub shade_dark: String,
    pub switch_on: String,
    pub switch_off: String,
    pub switch_half: String,
    pub success: String,
    pub up: String,
    pub down: String,
    pub star: String,
    pub folder: String,
    pub attention: String,
}

impl Default for Glyphs {
    fn default() -> Glyphs {
        Glyphs {
            spinner: "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".chars().map(String::from).collect(),
            pointer: "▶".to_string(),
            bar: "▌".to_string(),
            scrollbar: "┃".to_string(),
            prompt: "›".to_string(),
            detail: "◢".to_string(),
            marker: "◆".to_string(),
            separator: "·".to_string(),
            ok: "✓".to_string(),
            fail: "✗".to_string(),
            error: "✗".to_string(),
            rule: "━".to_string(),
            fill: "█".to_string(),
            empty: "░".to_string(),
            next: "▸".to_string(),
            shade_light: "░".to_string(),
            shade_medium: "▒".to_string(),
            shade_dark: "▓".to_string(),
            switch_on: "●".to_string(),
            switch_off: "○".to_string(),
            switch_half: "◐".to_string(),
            success: "✓".to_string(),
            up: "↑".to_string(),
            down: "↓".to_string(),
            star: "★".to_string(),
            folder: "▤".to_string(),
            attention: "!".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroColors {
    pub status: Vec<Rgb>,
    pub greeting: Vec<Rgb>,
    pub prompt: Vec<Rgb>,
}

impl Default for IntroColors {
    fn default() -> IntroColors {
        IntroColors {
            status: vec![Rgb(132, 139, 189), Rgb(185, 103, 255)],
            greeting: vec![Rgb(54, 249, 246), Rgb(255, 255, 255), Rgb(255, 42, 109)],
            prompt: vec![Rgb(73, 84, 149), Rgb(255, 42, 109)],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub enabled: bool,
    pub speed: f32,
    pub texts: BTreeMap<String, String>,
}

impl Motion {
    pub fn plays(&self, animations: bool) -> bool {
        animations && self.enabled
    }

    pub fn find_text(&self, key: &str) -> &str {
        self.texts.get(key).map_or("", String::as_str)
    }

    pub fn default_intro() -> Motion {
        Motion::with_texts(&[
            ("prompt", "press any key or click"),
            ("loading", "syncing chats"),
            ("ready", "{count} chats ready"),
            ("empty", "no chats yet, type a folder next to start one"),
        ])
    }

    pub fn default_outro() -> Motion {
        Motion::with_texts(&[("resuming", "resuming"), ("new_chat", "new chat in")])
    }

    fn with_texts(pairs: &[(&str, &str)]) -> Motion {
        Motion {
            enabled: true,
            speed: 1.0,
            texts: pairs
                .iter()
                .map(|(key, text)| (key.to_string(), text.to_string()))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalScheme {
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub black: Rgb,
    pub red: Rgb,
    pub green: Rgb,
    pub yellow: Rgb,
    pub blue: Rgb,
    pub purple: Rgb,
    pub cyan: Rgb,
    pub white: Rgb,
    pub bright_black: Rgb,
    pub bright_red: Rgb,
    pub bright_green: Rgb,
    pub bright_yellow: Rgb,
    pub bright_blue: Rgb,
    pub bright_purple: Rgb,
    pub bright_cyan: Rgb,
    pub bright_white: Rgb,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct TerminalLook {
    pub icon: Option<String>,
    pub background: Option<String>,
    pub background_opacity: f32,
    pub opacity: u8,
    pub acrylic: bool,
    pub font: String,
    pub font_size: u8,
    #[serde(skip)]
    pub scheme: Option<TerminalScheme>,
}

impl Default for TerminalLook {
    fn default() -> TerminalLook {
        TerminalLook {
            icon: None,
            background: None,
            background_opacity: 0.18,
            opacity: 90,
            acrylic: true,
            font: "Cascadia Code".to_string(),
            font_size: 11,
            scheme: None,
        }
    }
}
