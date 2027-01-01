mod card;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

pub use card::Card;
use card::paint_card;

use crate::color::ease_out;
use crate::settings::Settings;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

const SLIDE: Duration = Duration::from_millis(220);
const LIFETIME: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Done,
    Problem,
    Attention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Popup {
    pub kind: PopupKind,
    pub title: String,
    pub text: String,
    pub tab: Option<u64>,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClickedCard {
    Message(Popup),
    Pinned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupChange {
    Nothing,
    Cards,
    Places,
}

struct Shown {
    popup: Popup,
    since: Instant,
}

pub struct Popups {
    pub has_animations: bool,
    shown: Vec<Shown>,
    pinned: Option<(Popup, f32)>,
    cards: Vec<Card>,
}

fn start_with_capital(text: &str) -> String {
    let mut letters = text.chars();
    let Some(first) = letters.next() else {
        return String::new();
    };
    first.to_uppercase().chain(letters).collect()
}

impl Popup {
    pub fn new(kind: PopupKind, text: &str) -> Popup {
        let title = match kind {
            PopupKind::Done => "Done",
            PopupKind::Problem => "Problem",
            PopupKind::Attention => "Heads up",
        };
        Popup {
            kind,
            title: title.to_string(),
            text: start_with_capital(text),
            tab: None,
            help: String::new(),
        }
    }
}

impl Shown {
    fn count_left(&self, now: Instant) -> Duration {
        LIFETIME.saturating_sub(now.duration_since(self.since))
    }

    fn is_sliding(&self, now: Instant) -> bool {
        now.duration_since(self.since) < SLIDE || self.count_left(now) < SLIDE
    }

    fn find_visible_share(&self, now: Instant) -> f32 {
        let nearest_edge = now.duration_since(self.since).min(self.count_left(now));
        ease_out(nearest_edge.as_secs_f32() / SLIDE.as_secs_f32())
    }

    fn find_time_share(&self, now: Instant) -> f32 {
        self.count_left(now).as_secs_f32() / LIFETIME.as_secs_f32()
    }
}

impl Default for Popups {
    fn default() -> Popups {
        Popups {
            has_animations: true,
            shown: Vec::new(),
            pinned: None,
            cards: Vec::new(),
        }
    }
}

pub fn paint_samples(colors: &Colors, painter: &Painter, width: usize) -> Vec<String> {
    let samples = [
        (PopupKind::Attention, "needs your answer"),
        (PopupKind::Done, "is done"),
        (PopupKind::Problem, "stopped with an error"),
    ];
    let paint = |(kind, text): (PopupKind, &str)| {
        let popup = Popup {
            title: "my chat".to_string(),
            tab: Some(1),
            ..Popup::new(kind, text)
        };
        paint_card(&popup, width, width, width, 0, 0.7, (colors, painter)).rows
    };
    samples.into_iter().flat_map(paint).collect()
}

impl Popups {
    pub fn show(&mut self, popup: Popup) {
        self.show_at(popup, Instant::now());
    }

    fn show_at(&mut self, popup: Popup, now: Instant) {
        self.shown.retain(|shown| {
            let is_same_chat = popup.tab.is_some() && shown.popup.tab == popup.tab;
            shown.popup != popup && !is_same_chat
        });
        self.shown.push(Shown { popup, since: now });
        let extra = self.shown.len().saturating_sub(3);
        self.shown.drain(..extra);
    }

    pub fn pin(&mut self, pinned: Option<(Popup, f32)>) {
        self.pinned = pinned;
    }

    pub fn clear(&mut self) {
        self.shown.clear();
    }

    pub fn keep_only_chats(&mut self) {
        self.shown.retain(|shown| shown.popup.tab.is_some());
    }

    pub fn forget_tab(&mut self, id: u64) {
        self.shown.retain(|shown| shown.popup.tab != Some(id));
    }

    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    pub fn update(
        &mut self,
        size: (usize, usize),
        top: usize,
        (colors, painter): (&Colors, &Painter),
        now: Instant,
    ) -> PopupChange {
        self.shown.retain(|shown| !shown.count_left(now).is_zero());
        let cards = self.place(size, top, (colors, painter), now);
        let has_same_places = cards.len() == self.cards.len()
            && cards
                .iter()
                .zip(&self.cards)
                .all(|(new, old)| new.place == old.place);
        let change = match (cards == self.cards, has_same_places) {
            (true, _) => PopupChange::Nothing,
            (false, true) => PopupChange::Cards,
            (false, false) => PopupChange::Places,
        };
        self.cards = cards;
        change
    }

    pub fn update_on_home(
        &mut self,
        size: (usize, usize),
        settings: &Settings,
        look: (&Colors, &Painter),
    ) -> PopupChange {
        self.has_animations = settings.animations;
        self.update(size, 1, look, Instant::now())
    }

    fn place(
        &self,
        (cols, rows): (usize, usize),
        top: usize,
        look: (&Colors, &Painter),
        now: Instant,
    ) -> Vec<Card> {
        let mut cards = Vec::new();
        let mut next_top = top;
        let picture = look.0.notifications.sprite.as_ref();
        let widest = 46 + picture.map_or(0, |picture| picture.w + 1);
        let width = cols.saturating_sub(4).min(widest);
        if width < 20 {
            return cards;
        }
        let pinned = self.pinned.iter().map(|(popup, time)| (popup, 1.0, *time));
        let messages = self.shown.iter().rev().map(|shown| {
            let (share, time) = match self.has_animations {
                true => (shown.find_visible_share(now), shown.find_time_share(now)),
                false => (1.0, 1.0),
            };
            (&shown.popup, share, time)
        });
        for (popup, share, time) in pinned.chain(messages) {
            let visible = ((width + 2) as f32 * share).round() as usize;
            let card = paint_card(popup, width, visible, cols, next_top, time, look);
            next_top += card.place.h;
            if next_top > rows {
                break;
            }
            cards.push(card);
        }
        cards
    }

    pub fn find_wait(&self, usual: Duration) -> Duration {
        let now = Instant::now();
        let is_sliding = self.shown.iter().any(|shown| shown.is_sliding(now));
        let is_counting = self.pinned.as_ref().is_some_and(|(_, time)| *time < 1.0);
        let is_still = self.shown.is_empty() && !is_counting;
        match (is_still, is_sliding && self.has_animations) {
            (true, _) => usual,
            (false, true) => usual.min(Duration::from_millis(16)),
            (false, false) => usual.min(Duration::from_millis(120)),
        }
    }

    pub fn take_click(&mut self, col: usize, row: usize) -> Option<ClickedCard> {
        let index = self
            .cards
            .iter()
            .position(|card| card.place.contains(col, row))?;
        let Some(index) = index.checked_sub(usize::from(self.pinned.is_some())) else {
            return Some(ClickedCard::Pinned);
        };
        let at = self.shown.len().checked_sub(index + 1)?;
        Some(ClickedCard::Message(self.shown.remove(at).popup))
    }

    pub fn draw_over(&self, session: &mut Session) {
        for card in &self.cards {
            session.queue_block(&card.rows, card.place.x, card.place.y);
        }
        session.show_queued();
    }
}
