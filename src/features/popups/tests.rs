use std::time::{Duration, Instant};

use super::*;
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
