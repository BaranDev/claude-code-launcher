use serde::Deserialize;
use toml::Table;

use super::image::load_sprite_bytes;
use super::resolve_skin_path;
use super::sections::fix_glyph;
use super::{Skin, SkinIssue, Sprite, cap_list, issue, read_png_bytes, read_section};
use crate::color::Rgb;

pub(super) const NOTIFICATION_KEYS: &[&str] = &[
    "background",
    "text",
    "dim",
    "done",
    "problem",
    "attention",
    "corners",
    "top",
    "bottom",
    "sides",
    "picture",
    "picture_frames",
];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NotificationLook {
    pub background: Option<Rgb>,
    pub text: Option<Rgb>,
    pub dim: Option<Rgb>,
    pub done: Option<Rgb>,
    pub problem: Option<Rgb>,
    pub attention: Vec<Rgb>,
    pub corners: Vec<String>,
    pub top: Vec<String>,
    pub bottom: Vec<String>,
    pub sides: Vec<String>,
    pub picture: Option<String>,
    pub picture_frames: u32,
    #[serde(skip)]
    pub sprite: Option<Sprite>,
}

impl Default for NotificationLook {
    fn default() -> NotificationLook {
        NotificationLook {
            background: None,
            text: None,
            dim: None,
            done: None,
            problem: None,
            attention: Vec::new(),
            corners: Vec::new(),
            top: Vec::new(),
            bottom: Vec::new(),
            sides: Vec::new(),
            picture: None,
            picture_frames: 1,
            sprite: None,
        }
    }
}

pub(super) fn read_notifications(table: &Table, issues: &mut Vec<SkinIssue>) -> NotificationLook {
    let mut look: NotificationLook =
        read_section(table, "notifications", NOTIFICATION_KEYS, issues);
    cap_list(&mut look.attention, "notifications.attention", issues);
    if look.picture.as_deref() == Some("") {
        look.picture = None;
    }
    if !matches!(look.corners.len(), 0 | 4) {
        issues.push(issue(
            "notifications.corners",
            "needs exactly four characters, using the default".to_string(),
        ));
        look.corners.clear();
    }
    let lists = [
        ("notifications.corners", &mut look.corners, "+"),
        ("notifications.top", &mut look.top, "━"),
        ("notifications.bottom", &mut look.bottom, "━"),
        ("notifications.sides", &mut look.sides, "┃"),
    ];
    for (path, glyphs, usual) in lists {
        cap_list(glyphs, path, issues);
        for glyph in glyphs.iter_mut() {
            fix_glyph(glyph, usual, path, issues);
        }
    }
    look
}

fn read_picture(skin: &Skin, file: &str) -> Result<Sprite, String> {
    let frames = skin.colors.notifications.picture_frames;
    let sprite = match (skin.images.get(file), &skin.dir) {
        (Some(bytes), _) => load_sprite_bytes(file, bytes, frames)?,
        (None, Some(dir)) => {
            let bytes = read_png_bytes(&resolve_skin_path(dir, file)?)?;
            load_sprite_bytes(file, &bytes, frames)?
        }
        (None, None) => return Err(format!("`{file}` is not in [images], so it is skipped")),
    };
    match sprite.w <= 16 && sprite.h <= 12 {
        true => Ok(sprite),
        false => Err(format!(
            "{file} is {}x{} pixels for each frame, at most 16x12 fit, so it is skipped",
            sprite.w, sprite.h
        )),
    }
}

pub(crate) fn load_notification_picture(skin: &mut Skin, issues: &mut Vec<SkinIssue>) {
    let Some(file) = skin.colors.notifications.picture.clone() else {
        return;
    };
    match read_picture(skin, &file) {
        Ok(sprite) => skin.colors.notifications.sprite = Some(sprite),
        Err(message) => issues.push(issue("notifications.picture", message)),
    }
}
