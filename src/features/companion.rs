use crate::features::chat_tabs::host::TabHost;
use crate::features::chat_tabs::report::needs_answer;
use crate::features::tab_status::hook::TabState;
use crate::skin::Companion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Asleep,
    Awake,
    Working,
    NeedsYou,
    Happy,
}

fn pick_frame(frames: &[String], elapsed_ms: u128) -> &str {
    match frames.len() {
        0 => "",
        count => &frames[(elapsed_ms / 600) as usize % count],
    }
}

pub fn pick_face(companion: &Companion, mood: Mood, elapsed_ms: u128) -> &str {
    match mood {
        Mood::Asleep => &companion.asleep,
        Mood::Awake => &companion.awake,
        Mood::Happy => &companion.happy,
        Mood::Working => pick_frame(&companion.working, elapsed_ms),
        Mood::NeedsYou => pick_frame(&companion.needs_you, elapsed_ms),
    }
}

pub fn find_mood(tabs: &TabHost, is_away: bool) -> Mood {
    let mut mood = match is_away {
        true => Mood::Asleep,
        false => Mood::Awake,
    };
    for tab in tabs.tabs.iter().filter(|tab| tab.exit.is_none()) {
        let live = tab.live();
        match &live.state {
            state if needs_answer(state) => return Mood::NeedsYou,
            TabState::Working => mood = Mood::Working,
            TabState::YourTurn if !live.is_seen && mood != Mood::Working => mood = Mood::Happy,
            _ => {}
        }
    }
    mood
}

pub fn describe_mood(companion: &Companion, mood: Mood, tabs: &TabHost) -> String {
    let name = &companion.name;
    match mood {
        Mood::Asleep => format!("{name} is asleep"),
        Mood::Awake => format!("{name} is here"),
        Mood::Happy => format!("{name} has news, a chat is done"),
        Mood::NeedsYou => format!("{name} waves, a chat needs you"),
        Mood::Working => match tabs.count_working() {
            1 => format!("{name} watches 1 chat work"),
            count => format!("{name} watches {count} chats work"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::load_skin;
    use crate::term::{ColorMode, Painter};
    use std::path::Path;

    #[test]
    fn faces_follow_the_mood_and_moving_ones_change() {
        let companion = Companion::default();
        assert_eq!(pick_face(&companion, Mood::Asleep, 0), companion.asleep);
        assert_eq!(pick_face(&companion, Mood::Asleep, 9000), companion.asleep);
        assert_ne!(
            pick_face(&companion, Mood::Working, 0),
            pick_face(&companion, Mood::Working, 700)
        );
        let empty = Companion {
            working: Vec::new(),
            ..Companion::default()
        };
        assert_eq!(pick_face(&empty, Mood::Working, 0), "");
    }

    #[test]
    fn every_face_has_the_same_width_so_nothing_jumps() {
        let companion = Companion::default();
        let faces = companion.working.iter().chain(&companion.needs_you).chain([
            &companion.asleep,
            &companion.awake,
            &companion.happy,
        ]);
        for face in faces {
            assert_eq!(crate::text::width(face), 9, "{face}");
        }
    }

    #[test]
    fn without_open_chats_it_rests() {
        let (skin, _) = load_skin("synthwave", Path::new(""));
        let painter = Painter::new(ColorMode::TrueColor, true);
        let tabs = TabHost::new(Path::new(""), &skin, painter);
        assert_eq!(find_mood(&tabs, false), Mood::Awake);
        assert_eq!(find_mood(&tabs, true), Mood::Asleep);
        assert!(describe_mood(&skin.companion, Mood::Asleep, &tabs).ends_with("is asleep"));
    }
}
