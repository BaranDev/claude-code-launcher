use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use super::notification::NotificationLook;
use super::sections_model::{Companion, Glyphs, IntroColors, Motion, TabMarks, TerminalLook};
use crate::color::Rgb;

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub name: String,
    pub author: String,
    pub colors: Colors,
    pub text: Texts,
    pub logo: Logo,
    pub header: Header,
    pub scene: SceneSettings,
    pub layers: Vec<Layer>,
    pub tab: TabMarks,
    pub companion: Companion,
    pub glyphs: Glyphs,
    pub intro: Motion,
    pub intro_colors: IntroColors,
    pub outro: Motion,
    pub terminal: TerminalLook,
    pub images: BTreeMap<String, Vec<u8>>,
    pub dir: Option<PathBuf>,
}

impl Skin {
    pub fn is_package(&self) -> bool {
        self.dir.is_none() && !self.images.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub background: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub highlight_bg: Rgb,
    pub border_list: Rgb,
    pub border_search: Rgb,
    pub border_details: Rgb,
    pub border_footer: Rgb,
    pub label: Rgb,
    pub pointer: Rgb,
    pub scrollbar: Rgb,
    pub ghost: Rgb,
    pub shadow: Rgb,
    pub neon: Vec<Rgb>,
    pub project: Vec<Rgb>,
    pub age: [Rgb; 4],
    #[serde(skip)]
    pub notifications: NotificationLook,
}

impl Default for Colors {
    fn default() -> Colors {
        Colors {
            background: Rgb(26, 21, 40),
            text: Rgb(232, 227, 245),
            dim: Rgb(132, 139, 189),
            accent: Rgb(255, 42, 109),
            highlight_bg: Rgb(43, 27, 74),
            border_list: Rgb(185, 103, 255),
            border_search: Rgb(255, 42, 109),
            border_details: Rgb(54, 249, 246),
            border_footer: Rgb(73, 84, 149),
            label: Rgb(54, 249, 246),
            pointer: Rgb(54, 249, 246),
            scrollbar: Rgb(255, 42, 109),
            ghost: Rgb(90, 95, 143),
            shadow: Rgb(14, 3, 30),
            neon: vec![Rgb(54, 249, 246), Rgb(185, 103, 255), Rgb(255, 42, 109)],
            project: vec![
                Rgb(54, 249, 246),
                Rgb(255, 42, 109),
                Rgb(185, 103, 255),
                Rgb(114, 241, 184),
                Rgb(254, 222, 93),
                Rgb(255, 139, 57),
                Rgb(46, 226, 250),
            ],
            age: [
                Rgb(255, 42, 109),
                Rgb(254, 222, 93),
                Rgb(54, 249, 246),
                Rgb(132, 139, 189),
            ],
            notifications: NotificationLook::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Texts {
    pub title: String,
    pub title_image: Option<String>,
    pub brand: String,
    pub greeting_morning: String,
    pub greeting_afternoon: String,
    pub greeting_evening: String,
    pub greeting_night: String,
}

impl Texts {
    pub fn title_lines(&self) -> Vec<&str> {
        self.title.split('\n').collect()
    }

    pub fn title_joined(&self) -> String {
        self.title_lines().join(" ")
    }

    pub fn title_letter_count(&self) -> usize {
        self.title.chars().filter(|glyph| *glyph != '\n').count()
    }
}

impl Default for Texts {
    fn default() -> Texts {
        Texts {
            title: "CLAUDE\nLAUNCHER".to_string(),
            title_image: None,
            brand: String::new(),
            greeting_morning: "good morning, {name}".to_string(),
            greeting_afternoon: "good afternoon, {name}".to_string(),
            greeting_evening: "good evening, {name}".to_string(),
            greeting_night: "late night, {name}. let's cook".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tint {
    #[default]
    Neon,
    None,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Logo {
    pub file: Option<String>,
    pub size: u8,
    pub tint: Tint,
    pub shadow: bool,
    #[serde(skip)]
    pub is_file_explicit: bool,
}

impl Default for Logo {
    fn default() -> Logo {
        Logo {
            file: Some("logo.png".to_string()),
            size: 15,
            tint: Tint::Neon,
            shadow: true,
            is_file_explicit: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Header {
    pub image: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct SceneSettings {
    pub horizon: f32,
}

impl Default for SceneSettings {
    fn default() -> SceneSettings {
        SceneSettings { horizon: 0.62 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(try_from = "RawScale")]
pub enum Scale {
    #[default]
    Pixel,
    Fit,
    Fill,
    Factor(f32),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawScale {
    Name(String),
    Factor(f32),
}

impl TryFrom<RawScale> for Scale {
    type Error = String;

    fn try_from(raw: RawScale) -> Result<Scale, String> {
        match raw {
            RawScale::Name(name) if name == "pixel" => Ok(Scale::Pixel),
            RawScale::Name(name) if name == "fit" => Ok(Scale::Fit),
            RawScale::Name(name) if name == "fill" => Ok(Scale::Fill),
            RawScale::Name(name) => Err(format!(
                "`{name}` is not a scale, use \"pixel\", \"fit\", \"fill\" or a number"
            )),
            RawScale::Factor(factor) if factor.is_finite() && factor > 0.0 => {
                Ok(Scale::Factor(factor))
            }
            RawScale::Factor(_) => Err("a scale number must be above 0".to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct ImageLayer {
    pub file: String,
    pub anchor: Anchor,
    pub offset: [i32; 2],
    pub scale: Scale,
    pub frames: u32,
    pub fps: f32,
    pub scroll: [f32; 2],
    pub parallax: f32,
}

impl Default for ImageLayer {
    fn default() -> ImageLayer {
        ImageLayer {
            file: String::new(),
            anchor: Anchor::TopLeft,
            offset: [0, 0],
            scale: Scale::Pixel,
            frames: 1,
            fps: 8.0,
            scroll: [0.0, 0.0],
            parallax: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Layer {
    Sky {
        #[serde(default = "sky_colors")]
        colors: Vec<Rgb>,
    },
    Stars {
        #[serde(default = "default_star_density")]
        density: f32,
        #[serde(default = "star_twinkle")]
        twinkle: f32,
        #[serde(default = "sky_parallax")]
        parallax: f32,
    },
    Meteors {
        #[serde(default = "meteor_interval")]
        every_s: f32,
        #[serde(default = "sky_parallax")]
        parallax: f32,
        #[serde(default = "meteor_trail")]
        trail: Rgb,
    },
    Sun {
        #[serde(default = "sun_size")]
        size: f32,
        #[serde(default = "default_enabled")]
        stripes: bool,
        #[serde(default = "sun_colors")]
        colors: Vec<Rgb>,
        #[serde(default = "sun_glow")]
        glow: Rgb,
    },
    Mountains {
        #[serde(default = "mountain_peaks")]
        peaks: Vec<[f32; 2]>,
        #[serde(default = "mountain_color")]
        color: Rgb,
        #[serde(default = "mountain_rim")]
        rim: Rgb,
        #[serde(default = "mountain_shade")]
        shade: Rgb,
    },
    Horizon {
        #[serde(default = "horizon_color")]
        color: Rgb,
        #[serde(default = "default_enabled")]
        pulse: bool,
    },
    Grid {
        #[serde(default = "grid_color")]
        color: Rgb,
        #[serde(default = "floor_colors")]
        floor: Vec<Rgb>,
        #[serde(default = "grid_speed")]
        speed: f32,
    },
    Title {
        #[serde(default = "chrome_colors")]
        chrome: Vec<Rgb>,
    },
    Image(ImageLayer),
}

fn default_star_density() -> f32 {
    1.0
}

fn default_enabled() -> bool {
    true
}

fn sky_parallax() -> f32 {
    0.3
}

pub fn sky_colors() -> Vec<Rgb> {
    vec![
        Rgb(6, 2, 20),
        Rgb(22, 7, 52),
        Rgb(70, 14, 92),
        Rgb(170, 28, 118),
    ]
}

fn star_twinkle() -> f32 {
    0.45
}

fn meteor_interval() -> f32 {
    2.6
}

fn sun_size() -> f32 {
    0.14
}

pub fn sun_colors() -> Vec<Rgb> {
    vec![
        Rgb(255, 238, 112),
        Rgb(255, 166, 64),
        Rgb(255, 64, 122),
        Rgb(205, 32, 196),
    ]
}

fn sun_glow() -> Rgb {
    Rgb(255, 42, 109)
}

fn mountain_peaks() -> Vec<[f32; 2]> {
    vec![
        [0.06, 0.30],
        [0.17, 0.42],
        [0.29, 0.22],
        [0.71, 0.26],
        [0.83, 0.45],
        [0.95, 0.30],
    ]
}

fn mountain_color() -> Rgb {
    Rgb(42, 10, 72)
}

fn mountain_rim() -> Rgb {
    Rgb(255, 90, 200)
}

fn mountain_shade() -> Rgb {
    Rgb(8, 2, 22)
}

fn meteor_trail() -> Rgb {
    Rgb(54, 249, 246)
}

fn horizon_color() -> Rgb {
    Rgb(255, 120, 215)
}

fn grid_color() -> Rgb {
    Rgb(255, 46, 190)
}

pub fn floor_colors() -> Vec<Rgb> {
    vec![Rgb(70, 12, 96), Rgb(18, 5, 40), Rgb(8, 3, 20)]
}

pub fn chrome_colors() -> Vec<Rgb> {
    vec![
        Rgb(54, 249, 246),
        Rgb(210, 250, 255),
        Rgb(255, 255, 255),
        Rgb(255, 42, 109),
        Rgb(255, 139, 57),
    ]
}

fn grid_speed() -> f32 {
    1.6
}

pub fn default_layers() -> Vec<Layer> {
    vec![
        Layer::Sky {
            colors: sky_colors(),
        },
        Layer::Stars {
            density: default_star_density(),
            twinkle: star_twinkle(),
            parallax: sky_parallax(),
        },
        Layer::Meteors {
            every_s: meteor_interval(),
            parallax: sky_parallax(),
            trail: meteor_trail(),
        },
        Layer::Sun {
            size: sun_size(),
            stripes: true,
            colors: sun_colors(),
            glow: sun_glow(),
        },
        Layer::Mountains {
            peaks: mountain_peaks(),
            color: mountain_color(),
            rim: mountain_rim(),
            shade: mountain_shade(),
        },
        Layer::Horizon {
            color: horizon_color(),
            pulse: true,
        },
        Layer::Grid {
            color: grid_color(),
            floor: floor_colors(),
            speed: grid_speed(),
        },
        Layer::Title {
            chrome: chrome_colors(),
        },
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinIssue {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for SkinIssue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.path.is_empty() {
            true => write!(formatter, "{}", self.message),
            false => write!(formatter, "{}: {}", self.path, self.message),
        }
    }
}
