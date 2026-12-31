use std::time::{Duration, Instant};

use super::*;
use crate::color::Rgb;
use crate::skin::{list_builtin_skins, load_builtin_skin, parse_skin};
use crate::term::ColorMode;

fn plain(card: &Card) -> Vec<String> {
    card.rows.iter().map(|row| read_letters(row)).collect()
}

fn read_letters(row: &str) -> String {
    let mut letters = String::new();
    let mut is_escape = false;
    for letter in row.chars() {
        match (is_escape, letter) {
            (false, '\x1b') => is_escape = true,
            (false, _) => letters.push(letter),
            (true, _) => is_escape = !letter.is_ascii_alphabetic(),
        }
    }
    letters
}

struct Scene {
    popups: Popups,
    start: Instant,
    painter: Painter,
}

impl Scene {
    fn new(is_unicode: bool) -> Scene {
        Scene {
            popups: Popups::default(),
            start: Instant::now(),
            painter: Painter::new(ColorMode::TrueColor, is_unicode),
        }
    }

    fn show(&mut self, popup: Popup, at_ms: u64) {
        let at = self.start + Duration::from_millis(at_ms);
        self.popups.show_at(popup, at);
    }

    fn update(&mut self, size: (usize, usize), at_ms: u64) -> PopupChange {
        let at = self.start + Duration::from_millis(at_ms);
        let look = (&Colors::default(), &self.painter);
        self.popups.update(size, 1, look, at)
    }
}

fn chat_alert(tab: u64, text: &str) -> Popup {
    Popup {
        title: "Storefront".to_string(),
        tab: Some(tab),
        ..Popup::new(PopupKind::Attention, text)
    }
}

#[test]
fn a_popup_slides_in_from_the_right_stays_and_leaves() {
    let mut scene = Scene::new(true);
    scene.show(Popup::new(PopupKind::Done, "saved to C:\\notes.md"), 0);
    assert_eq!(scene.update((120, 30), 60), PopupChange::Places);
    let early = scene.popups.cards()[0].place;
    assert!(early.x > 72 && early.x + early.w <= 120, "{early:?}");
    assert_eq!(scene.update((120, 30), 1000), PopupChange::Places);
    let settled = scene.popups.cards()[0].place;
    assert_eq!((settled.x, settled.y, settled.w), (72, 1, 46));
    let rows = plain(&scene.popups.cards()[0]);
    assert!(rows[1].contains("✓ Done"), "{rows:?}");
    assert!(rows[2].contains("Saved to C:\\notes.md"), "{rows:?}");
    assert_eq!(scene.update((120, 30), 1000), PopupChange::Nothing);
    assert_eq!(scene.update((120, 30), 2000), PopupChange::Cards);
    assert_eq!(scene.update((120, 30), 3001), PopupChange::Places);
    assert!(scene.popups.cards().is_empty());
}

#[test]
fn without_animations_it_appears_at_once_and_holds_still() {
    let mut scene = Scene::new(true);
    scene.popups.has_animations = false;
    scene.show(Popup::new(PopupKind::Problem, "folder is gone"), 0);
    assert_eq!(scene.update((120, 30), 0), PopupChange::Places);
    assert_eq!(scene.popups.cards()[0].place.x, 72);
    assert_eq!(scene.update((120, 30), 2900), PopupChange::Nothing);
    assert_eq!(scene.update((120, 30), 3001), PopupChange::Places);
}

#[test]
fn every_kind_leaves_after_three_seconds() {
    for kind in [PopupKind::Done, PopupKind::Problem, PopupKind::Attention] {
        let mut scene = Scene::new(true);
        scene.show(Popup::new(kind, "renamed"), 0);
        scene.update((120, 30), 2700);
        assert_eq!(scene.popups.cards().len(), 1);
        scene.update((120, 30), 3001);
        assert!(scene.popups.cards().is_empty());
    }
}

#[test]
fn every_row_is_as_wide_as_the_card_at_any_size() {
    for is_unicode in [true, false] {
        let mut scene = Scene::new(is_unicode);
        scene.show(chat_alert(1, "needs your answer"), 0);
        scene.show(
            Popup::new(
                PopupKind::Done,
                "日本 a_very_long_word_with_no_space_in_it_at_all_so_it_must_break",
            ),
            0,
        );
        for cols in 1..160 {
            for at_ms in [0, 40, 110, 900, 2900] {
                scene.update((cols, 40), at_ms);
                for card in scene.popups.cards() {
                    assert!(card.place.x + card.place.w <= cols);
                    let widths: Vec<usize> = plain(card)
                        .iter()
                        .map(|row| crate::text::width(row))
                        .collect();
                    assert!(
                        widths.iter().all(|width| *width == card.place.w),
                        "{cols} {at_ms} {widths:?} {:?}",
                        card.place
                    );
                }
            }
        }
    }
}

#[test]
fn the_newest_sits_on_top_and_only_three_stay() {
    let mut scene = Scene::new(true);
    for number in 1..=4 {
        scene.show(
            Popup::new(PopupKind::Done, &format!("saved {number}")),
            number,
        );
    }
    scene.update((120, 40), 1000);
    let cards = scene.popups.cards();
    assert_eq!(cards.len(), 3);
    assert!(plain(&cards[0])[2].contains("Saved 4"));
    assert!(plain(&cards[2])[2].contains("Saved 2"));
    assert_eq!(cards[1].place.y, cards[0].place.y + cards[0].place.h);
    scene.update((120, 9), 1000);
    assert_eq!(scene.popups.cards().len(), 2);
}

#[test]
fn a_chat_has_one_popup_and_a_click_names_its_tab() {
    let mut scene = Scene::new(true);
    scene.show(chat_alert(7, "is done"), 0);
    scene.show(chat_alert(7, "needs your answer"), 10);
    scene.show(Popup::new(PopupKind::Done, "renamed"), 20);
    scene.update((120, 40), 1000);
    assert_eq!(scene.popups.cards().len(), 2);
    let chat = scene.popups.cards()[1].place;
    assert_eq!(scene.popups.take_click(3, 3), None);
    let clicked = scene.popups.take_click(chat.x + 2, chat.y + 1);
    let Some(ClickedCard::Message(clicked)) = clicked else {
        panic!("the click missed the card");
    };
    assert_eq!(clicked.tab, Some(7));
    scene.show(chat_alert(8, "is done"), 30);
    scene.popups.keep_only_chats();
    scene.update((120, 40), 1000);
    assert_eq!(scene.popups.cards().len(), 1);
    scene.popups.forget_tab(8);
    scene.update((120, 40), 1000);
    assert!(scene.popups.cards().is_empty());
}

#[test]
fn a_pinned_card_stays_on_top_until_it_is_taken_away() {
    let mut scene = Scene::new(true);
    let pinned = Popup {
        help: "F2 then c switches, or click".to_string(),
        ..Popup::new(PopupKind::Attention, "Main is at its limit.")
    };
    scene.popups.pin(Some((pinned, 0.5)));
    scene.show(Popup::new(PopupKind::Done, "Saved."), 0);
    scene.update((120, 30), 1_000);
    assert_eq!(scene.popups.cards().len(), 2);
    let first = plain(&scene.popups.cards()[0]).join("\n");
    assert!(first.contains("Main is at its limit."), "{first}");
    assert!(first.contains("F2 then c switches"), "{first}");
    scene.popups.clear();
    scene.popups.keep_only_chats();
    scene.update((120, 30), 600_000);
    let place = scene.popups.cards()[0].place;
    let click = scene.popups.take_click(place.x + 2, place.y + 1);
    assert_eq!(click, Some(ClickedCard::Pinned));
    scene.popups.pin(None);
    scene.update((120, 30), 600_100);
    assert!(scene.popups.cards().is_empty());
}

fn find_luminance(Rgb(red, green, blue): Rgb) -> f32 {
    let light = |part: u8| {
        let share = f32::from(part) / 255.0;
        match share <= 0.03928 {
            true => share / 12.92,
            false => ((share + 0.055) / 1.055).powf(2.4),
        }
    };
    0.2126 * light(red) + 0.7152 * light(green) + 0.0722 * light(blue)
}

fn find_contrast(one: Rgb, other: Rgb) -> f32 {
    let (one, other) = (find_luminance(one), find_luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[test]
fn messages_are_easy_to_read_in_every_built_in_skin() {
    for (name, _) in list_builtin_skins() {
        let colors = load_builtin_skin(name).unwrap().unwrap().0.colors;
        let own = &colors.notifications;
        let background = own.background.unwrap_or(colors.highlight_bg);
        let first = own.attention.first().or(colors.neon.first());
        let inks = [
            ("text", own.text.unwrap_or(colors.text), 7.0),
            ("dim", own.dim.unwrap_or(colors.dim), 4.5),
            ("done", own.done.unwrap_or(colors.label), 4.0),
            ("problem", own.problem.unwrap_or(colors.accent), 4.0),
            ("attention", *first.unwrap(), 4.0),
        ];
        for (part, ink, least) in inks {
            let contrast = find_contrast(ink, background);
            assert!(contrast >= least, "{name} {part} {contrast}");
        }
    }
}

#[test]
fn a_built_in_card_keeps_its_picture_frame_and_width() {
    for (name, _) in list_builtin_skins() {
        let skin = load_builtin_skin(name).unwrap().unwrap().0;
        let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
        let picture = skin.colors.notifications.sprite.clone().unwrap();
        let mut scene = Scene::new(true);
        scene.show(chat_alert(1, "Needs your answer"), 0);
        for cols in 1..140 {
            for at_ms in [0, 40, 110, 900, 2900] {
                let at = scene.start + Duration::from_millis(at_ms);
                scene
                    .popups
                    .update((cols, 40), 1, (&skin.colors, &painter), at);
                for card in scene.popups.cards() {
                    let widths = plain(card);
                    let is_even = |row: &String| crate::text::width(row) == card.place.w;
                    assert!(widths.iter().all(is_even), "{name} {cols} {at_ms}");
                    assert!(card.place.x + card.place.w <= cols);
                }
            }
        }
        let at = scene.start + Duration::from_millis(900);
        let look = (&skin.colors, &painter);
        scene.popups.update((120, 40), 1, look, at);
        let card = &scene.popups.cards()[0];
        assert!(card.rows.len() * 2 >= picture.h, "{name}");
        assert!(card.rows[1].contains('▀'), "{name}");
        assert!(plain(card)[3].contains("F2 then n opens it, or click"));
        scene.popups.update((40, 40), 1, look, at);
        assert_eq!(scene.popups.cards()[0].place.w, 36);
    }
}

#[test]
fn a_skin_sets_the_colors_and_the_mark_of_messages() {
    let text = "[notifications]\nbackground = \"#010203\"\ntext = \"#040506\"\ndim = \"#070809\"\nattention = [\"#0A0B0C\"]\n[glyphs]\nattention = \"*\"\n";
    let (skin, issues) = parse_skin(text, None);
    assert!(issues.is_empty(), "{issues:?}");
    let painter = Painter::new(ColorMode::TrueColor, true).with_glyphs(&skin.glyphs);
    let mut scene = Scene::new(true);
    scene.show(chat_alert(1, "Needs your answer"), 0);
    let at = scene.start + Duration::from_millis(1000);
    scene
        .popups
        .update((100, 30), 1, (&skin.colors, &painter), at);
    let card = &scene.popups.cards()[0];
    assert!(plain(card)[1].contains("* Storefront"));
    assert!(card.rows.iter().all(|row| row.contains("48;2;1;2;3")));
    assert!(card.rows[1].contains("38;2;10;11;12"));
    assert!(card.rows[2].contains("38;2;4;5;6"));
    assert!(card.rows[3].contains("38;2;7;8;9"));
}
