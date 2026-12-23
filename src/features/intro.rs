use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::canvas::Canvas;
use crate::chats::Chat;
use crate::chats::index::IndexProgress;
use crate::color::{Rgb, ease_out, mix};
use crate::scene::{Frame, ImageSet, Scene, darken_canvas, draw_logo};
use crate::skin::{Glyphs, Skin, Texts, Tint};
use crate::term::input::{Input, poll_input};
use crate::term::session::Session;
use crate::term::{Caps, ColorMode, Painter};
use crate::text;

use super::loading::describe_progress;
use super::{Feature, Support};

pub struct Intro;

impl Feature for Intro {
    fn name(&self) -> &'static str {
        "Intro animation"
    }

    fn support(&self, caps: &Caps, size: (usize, usize)) -> Support {
        if is_too_small(size) {
            return Support::Unavailable("terminal smaller than 60x18".to_string());
        }
        if caps.colors == ColorMode::Palette16 {
            return Support::Fallback("16 colors, gradients are banded".to_string());
        }
        Support::Full
    }
}

fn is_too_small(size: (usize, usize)) -> bool {
    size.0 < 60 || size.1 < 18
}

pub fn greeting(texts: &Texts, name: &str, hour: u8) -> String {
    let template = match hour {
        5..=11 => &texts.greeting_morning,
        12..=16 => &texts.greeting_afternoon,
        17..=21 => &texts.greeting_evening,
        _ => &texts.greeting_night,
    };
    template.replace("{name}", name)
}

fn read_local_hour() -> u8 {
    jiff::Zoned::now().hour() as u8
}

fn smoothstep(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

fn fade_in(t: f32, delay: f32, span: f32) -> f32 {
    ((t - delay) / span).clamp(0.0, 1.0)
}

fn stage_frame(skin: &Skin, t: f32, pan: f32, cam: usize) -> Frame {
    let settle = (t - 1.6).clamp(0.0, 1.0);
    let bob = (((t - 1.6) * 1.1 - 0.5).sin() - 0.48) * 0.3 * settle;
    let letters = skin.text.title_letter_count();
    Frame {
        t,
        rise: ease_out(t),
        lift: bob + pan * 2.5,
        cam,
        fade: 0.0,
        title_alpha: (0..letters)
            .map(|index| fade_in(t, 0.45 + index as f32 * 0.07, 0.18))
            .collect(),
    }
}

fn draw_corner_logo(canvas: &mut Canvas, skin: &Skin, images: &ImageSet, t: f32, cam: usize) {
    let Some(logo) = &images.logo else {
        return;
    };
    let tint: &[Rgb] = match skin.logo.tint {
        Tint::Neon => &skin.colors.neon,
        Tint::None => &[],
    };
    let shadow = skin.logo.shadow.then_some(skin.colors.shadow);
    let x = canvas.w as i32 - 23;
    let y = canvas.h as i32 - 16 - cam as i32;
    draw_logo(canvas, logo, x, y, fade_in(t, 1.2, 0.4), tint, shadow);
}

fn centered_column(w: usize, text_width: usize) -> usize {
    w.saturating_sub(text_width) / 2
}

fn put_overlay_line(
    canvas: &mut Canvas,
    row: usize,
    shift: usize,
    col: usize,
    text: &str,
    stops: &[Rgb],
) {
    let Some(shifted_row) = row.checked_sub(shift) else {
        return;
    };
    canvas.put_text(shifted_row, col, text, stops);
}

fn typed_greeting(greet: &str, t: f32, bar: &str) -> String {
    let count = ((t - 0.95).max(0.0) * 35.0) as usize;
    let typed: String = greet.chars().take(count).collect();
    if typed.is_empty() {
        return typed;
    }
    let is_typing = typed.chars().count() < greet.chars().count();
    let cursor = match is_typing || (t * 4.0) as i64 % 2 == 1 {
        true => bar,
        false => " ",
    };
    format!("{typed}{cursor}")
}

#[allow(clippy::too_many_arguments)]
pub fn intro_frame(
    scene: &Scene,
    skin: &Skin,
    images: &ImageSet,
    t: f32,
    u: f32,
    greet: &str,
    status: &str,
    w: usize,
) -> Canvas {
    let pan = smoothstep(u);
    let cam = (pan * scene.rows() as f32 * 2.0 * 1.2) as usize;
    let mut canvas = scene.render(skin, images, &stage_frame(skin, t, pan, cam));
    if w >= 110 && t > 1.2 {
        draw_corner_logo(&mut canvas, skin, images, t, cam);
    }
    if u > 0.65 {
        darken_canvas(&mut canvas, (u - 0.65) / 0.35);
        return canvas;
    }
    draw_overlay(&mut canvas, skin, t, u, greet, status, w, cam / 2);
    canvas
}

#[allow(clippy::too_many_arguments)]
fn draw_overlay(
    canvas: &mut Canvas,
    skin: &Skin,
    t: f32,
    u: f32,
    greet: &str,
    status: &str,
    w: usize,
    shift: usize,
) {
    let rows = canvas.h / 2;
    let status_col = centered_column(w, text::width(status));
    put_overlay_line(
        canvas,
        rows.saturating_sub(3),
        shift,
        status_col,
        status,
        &skin.intro_colors.status,
    );
    let typed = typed_greeting(greet, t, &skin.glyphs.bar);
    let greet_col = centered_column(w, text::width(greet));
    if !typed.is_empty() {
        put_overlay_line(
            canvas,
            rows.saturating_sub(5),
            shift,
            greet_col,
            &typed,
            &skin.intro_colors.greeting,
        );
    }
    if t > 1.8 && u == 0.0 {
        let rest = skin.intro_colors.prompt[0];
        let peak = skin.intro_colors.prompt[1];
        let glow = mix(rest, peak, 0.5 + 0.5 * (t * 3.0).sin());
        let prompt = format!("{}  {}", skin.intro.find_text("prompt"), skin.glyphs.next);
        let prompt_col = centered_column(w, text::width(&prompt));
        put_overlay_line(
            canvas,
            rows.saturating_sub(2),
            shift,
            prompt_col,
            &prompt,
            &[glow, glow],
        );
    }
    if w >= 110 && t > 1.4 {
        let brand_col = w - 11;
        put_overlay_line(
            canvas,
            rows.saturating_sub(6),
            shift,
            brand_col,
            &skin.text.brand,
            &skin.colors.neon,
        );
    }
}

pub fn pick_spinner_frame(skin: &Skin, is_unicode: bool, frame: usize) -> String {
    let spinner: Vec<String> = match is_unicode {
        true => skin.glyphs.spinner.clone(),
        false => "|/-\\".chars().map(String::from).collect(),
    };
    spinner[frame % spinner.len()].clone()
}

fn describe_status(
    skin: &Skin,
    is_loading: bool,
    chat_count: usize,
    t: f32,
    is_unicode: bool,
    progress: (usize, usize),
) -> String {
    let texts = &skin.intro;
    if is_loading {
        let spinner = pick_spinner_frame(skin, is_unicode, (t * 12.0) as usize);
        let label = match progress.1 {
            0 => texts.find_text("loading").to_string(),
            total => describe_progress(progress.0, total),
        };
        return format!("{spinner} {label}");
    }
    let marker = &skin.glyphs.marker;
    if chat_count > 0 {
        let ready = texts
            .find_text("ready")
            .replace("{count}", &chat_count.to_string());
        return format!("{marker} {ready}");
    }
    format!("{marker} {}", texts.find_text("empty"))
}

struct Stage {
    scene: Scene,
    images: ImageSet,
    size: (usize, usize),
}

fn build_stage(session: &Session, skin: &Skin, size: (usize, usize), cache_dir: &Path) -> Stage {
    let (images, _issues) = ImageSet::load(skin, session.caps.colors, size.0, size.1, cache_dir);
    Stage {
        scene: Scene::new(skin, size.0, size.1),
        images,
        size,
    }
}

struct Loading {
    chats: Option<Vec<Chat>>,
    is_open: bool,
}

pub enum ChatLoad {
    Loaded(Vec<Chat>),
    Pending,
    Lost,
}

impl Loading {
    fn new() -> Loading {
        Loading {
            chats: None,
            is_open: true,
        }
    }

    fn into_chat_load(self) -> ChatLoad {
        match (self.chats, self.is_open) {
            (Some(chats), _) => ChatLoad::Loaded(chats),
            (None, true) => ChatLoad::Pending,
            (None, false) => ChatLoad::Lost,
        }
    }

    fn poll(&mut self, receiver: &Receiver<Vec<Chat>>) {
        if self.chats.is_some() || !self.is_open {
            return;
        }
        match receiver.try_recv() {
            Ok(chats) => self.chats = Some(chats),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.is_open = false,
        }
    }

    fn is_loading(&self) -> bool {
        self.chats.is_none() && self.is_open
    }

    fn count(&self) -> usize {
        self.chats.as_ref().map_or(0, Vec::len)
    }
}

fn has_close_request() -> bool {
    let mut requested = false;
    while let Some(input) = poll_input(Duration::from_millis(1)) {
        requested |= matches!(input, Input::Key(_) | Input::Click { .. });
    }
    requested
}

fn frame_budget(t: f32, speed: f32) -> Duration {
    let fps = match t < 90.0 {
        true => 30.0,
        false => 12.0,
    };
    Duration::from_secs_f32(1.0 / (fps * speed.clamp(0.5, 2.0)))
}

fn pick_skin_glyphs(skin: &Skin, is_unicode: bool) -> Skin {
    match is_unicode {
        true => skin.clone(),
        false => Skin {
            glyphs: Glyphs::default(),
            ..skin.clone()
        },
    }
}

fn sleep_until(deadline: Instant) {
    let wake = deadline
        .checked_sub(Duration::from_millis(2))
        .unwrap_or(deadline);
    let now = Instant::now();
    if wake > now {
        std::thread::sleep(wake - now);
    }
}

pub fn play_intro(
    session: &mut Session,
    skin: &Skin,
    chats: &Receiver<Vec<Chat>>,
    name: &str,
    cache_dir: &Path,
    progress: &IndexProgress,
) -> ChatLoad {
    let mut loading = Loading::new();
    let size = session.size();
    if is_too_small(size) {
        loading.poll(chats);
        return loading.into_chat_load();
    }
    let skin = &pick_skin_glyphs(skin, session.caps.unicode);
    let speed = skin.intro.speed.clamp(0.5, 2.0);
    let greet = greeting(&skin.text, name, read_local_hour());
    let painter = Painter::new(session.caps.colors, session.caps.unicode);
    let mut stage = build_stage(session, skin, size, cache_dir);
    let start = Instant::now();
    let mut closing_since: Option<f32> = None;
    session.clear();
    loop {
        let frame_start = Instant::now();
        let t = start.elapsed().as_secs_f32() * speed;
        if has_close_request() && closing_since.is_none() && t > 0.15 {
            closing_since = Some(t);
        }
        let size = session.size();
        if size != stage.size {
            if is_too_small(size) {
                break;
            }
            stage = build_stage(session, skin, size, cache_dir);
            session.clear();
        }
        let u = closing_since.map_or(0.0, |since| (t - since) / 0.9);
        if u >= 1.0 {
            break;
        }
        loading.poll(chats);
        let counts = (
            progress.done.load(Ordering::Relaxed),
            progress.total.load(Ordering::Relaxed),
        );
        let status = describe_status(
            skin,
            loading.is_loading(),
            loading.count(),
            t,
            session.caps.unicode,
            counts,
        );
        let mut canvas = intro_frame(
            &stage.scene,
            skin,
            &stage.images,
            t,
            u,
            &greet,
            &status,
            stage.size.0,
        );
        session.melt_edges(&mut canvas);
        let lines: Vec<String> = canvas
            .to_lines(&painter)
            .iter()
            .map(|line| painter.plain(line).into_owned())
            .collect();
        session.draw_rows(&lines, 0);
        sleep_until(frame_start + frame_budget(t, speed));
    }
    session.clear();
    loading.poll(chats);
    loading.into_chat_load()
}

#[cfg(test)]
mod tests;
