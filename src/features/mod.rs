pub mod actions;
pub mod actions_box;
pub mod chat_wrap;
pub mod details;
pub mod intro;
pub mod issues_menu;
pub mod loading;
pub mod outro;
pub mod panel;
pub mod picker;
pub mod settings_panel;
pub mod skin_editor;
pub mod star_prompt;
pub mod status;
pub mod tab_status;
pub mod update_prompt;
pub mod update_prompt_run;
pub mod welcome;
pub mod whats_new;
pub mod whats_new_flow;
pub mod whats_new_format;
pub mod whats_new_once;

#[cfg(test)]
mod actions_screens_tests;
#[cfg(test)]
mod actions_tests;
#[cfg(test)]
mod issues_menu_tests;
#[cfg(test)]
mod loading_tests;
#[cfg(test)]
mod star_prompt_tests;
#[cfg(test)]
mod update_prompt_tests;
#[cfg(test)]
mod welcome_tests;
#[cfg(test)]
mod whats_new_every_tests;
#[cfg(test)]
mod whats_new_format_tests;
#[cfg(test)]
mod whats_new_tests;

use crate::search::scopes::SCOPES;
use crate::term::{Caps, ColorMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Support {
    Full,
    Fallback(String),
    Unavailable(String),
}

pub trait Feature {
    fn name(&self) -> &'static str;
    fn support(&self, caps: &Caps, size: (usize, usize)) -> Support;

    fn notes(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct MouseSupport;

impl Feature for MouseSupport {
    fn name(&self) -> &'static str {
        "Mouse"
    }

    fn support(&self, caps: &Caps, _size: (usize, usize)) -> Support {
        if caps.mouse {
            return Support::Full;
        }
        Support::Unavailable("this terminal does not report the mouse".to_string())
    }
}

pub struct PromptSearch;

impl Feature for PromptSearch {
    fn name(&self) -> &'static str {
        "Prompt search"
    }

    fn notes(&self) -> Vec<String> {
        SCOPES
            .iter()
            .map(|scope| format!("{}  {}", scope.token, scope.hint))
            .collect()
    }

    fn support(&self, _caps: &Caps, _size: (usize, usize)) -> Support {
        Support::Full
    }
}

pub struct RenameChats;

impl Feature for RenameChats {
    fn name(&self) -> &'static str {
        "Rename chats"
    }

    fn notes(&self) -> Vec<String> {
        vec!["ctrl+r renames the highlighted chat, like /rename".to_string()]
    }

    fn support(&self, _caps: &Caps, _size: (usize, usize)) -> Support {
        Support::Full
    }
}

pub struct Skins;

impl Feature for Skins {
    fn name(&self) -> &'static str {
        "Skins"
    }

    fn support(&self, caps: &Caps, _size: (usize, usize)) -> Support {
        if caps.colors == ColorMode::Palette16 {
            return Support::Fallback("16 colors, skin colors are approximated".to_string());
        }
        Support::Full
    }
}

pub struct ImageLayers;

impl Feature for ImageLayers {
    fn name(&self) -> &'static str {
        "Image layers"
    }

    fn support(&self, caps: &Caps, _size: (usize, usize)) -> Support {
        if !caps.unicode {
            return Support::Fallback("ASCII mode draws images as shaded blocks".to_string());
        }
        Support::Full
    }
}

pub fn all_features() -> Vec<Box<dyn Feature>> {
    vec![
        Box::new(intro::Intro),
        Box::new(picker::Picker::new()),
        Box::new(details::Details),
        Box::new(outro::Outro),
        Box::new(MouseSupport),
        Box::new(PromptSearch),
        Box::new(RenameChats),
        Box::new(tab_status::TabStatus),
        Box::new(Skins),
        Box::new(ImageLayers),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::detect_caps;

    fn caps_with(pairs: &'static [(&'static str, &'static str)], windows: bool) -> Caps {
        detect_caps(
            &|name| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            },
            windows,
            false,
        )
    }

    #[test]
    fn every_feature_has_a_distinct_name() {
        let names: Vec<&str> = all_features()
            .iter()
            .map(|feature| feature.name())
            .collect();
        assert_eq!(
            names,
            [
                "Intro animation",
                "Chat list",
                "Details pane",
                "Outro animation",
                "Mouse",
                "Prompt search",
                "Rename chats",
                "Tab status",
                "Skins",
                "Image layers"
            ]
        );
    }

    #[test]
    fn mouse_is_unavailable_without_mouse_reporting() {
        let linux = caps_with(&[("TERM", "linux")], false);
        assert!(matches!(
            MouseSupport.support(&linux, (120, 30)),
            Support::Unavailable(_)
        ));
        assert_eq!(
            MouseSupport.support(&caps_with(&[], true), (120, 30)),
            Support::Full
        );
    }

    #[test]
    fn skins_fall_back_in_16_colors() {
        let sixteen = caps_with(&[("CLAUDE_LAUNCHER_COLORS", "16")], true);
        assert_eq!(
            Skins.support(&sixteen, (120, 30)),
            Support::Fallback("16 colors, skin colors are approximated".to_string())
        );
        assert_eq!(
            Skins.support(&caps_with(&[], true), (120, 30)),
            Support::Full
        );
    }

    #[test]
    fn image_layers_fall_back_without_unicode() {
        let ascii = caps_with(&[("CLAUDE_LAUNCHER_ASCII", "1")], true);
        assert_eq!(
            ImageLayers.support(&ascii, (120, 30)),
            Support::Fallback("ASCII mode draws images as shaded blocks".to_string())
        );
        let unicode = caps_with(&[("CLAUDE_LAUNCHER_ASCII", "0")], true);
        assert_eq!(ImageLayers.support(&unicode, (120, 30)), Support::Full);
    }

    #[test]
    fn rename_chats_is_always_full() {
        let caps = caps_with(&[("TERM", "linux")], false);
        assert_eq!(RenameChats.support(&caps, (1, 1)), Support::Full);
    }

    #[test]
    fn prompt_search_is_always_full() {
        assert_eq!(
            PromptSearch.support(&caps_with(&[], true), (1, 1)),
            Support::Full
        );
    }

    #[test]
    fn prompt_search_notes_list_every_scope() {
        let notes = PromptSearch.notes();
        assert_eq!(notes.len(), SCOPES.len());
        for (note, scope) in notes.iter().zip(SCOPES.iter()) {
            assert!(note.starts_with(scope.token));
            assert!(note.contains(scope.hint));
        }
    }

    #[test]
    fn size_decides_chat_list_details_and_outro() {
        let caps = caps_with(&[("CLAUDE_LAUNCHER_COLORS", "truecolor")], true);
        let list = picker::Picker::new();
        assert_eq!(list.support(&caps, (120, 30)), Support::Full);
        assert!(matches!(list.support(&caps, (30, 8)), Support::Fallback(_)));
        assert!(matches!(
            list.support(&caps, (10, 3)),
            Support::Unavailable(_)
        ));
        assert_eq!(details::Details.support(&caps, (120, 30)), Support::Full);
        assert!(matches!(
            details::Details.support(&caps, (120, 15)),
            Support::Unavailable(_)
        ));
        assert_eq!(outro::Outro.support(&caps, (120, 30)), Support::Full);
        assert!(matches!(
            outro::Outro.support(&caps, (59, 30)),
            Support::Fallback(_)
        ));
    }
}
