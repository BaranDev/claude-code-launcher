use super::host::TabHost;
use super::report::needs_answer;
use super::tab::ChatTab;
use crate::features::tab_status::hook::{TabState, build_sequence};

pub fn build_alert(text: &str) -> Vec<u8> {
    let clean: String = text.chars().filter(|letter| !letter.is_control()).collect();
    format!("\u{7}\u{1b}]9;{clean}\u{7}").into_bytes()
}

fn describe_notice(name: &str, notice: &TabState) -> Option<String> {
    match notice {
        TabState::YourTurn => Some(format!("{name} is done")),
        TabState::Failed => Some(format!("{name} stopped with an error")),
        state if needs_answer(state) => Some(format!("{name} needs your answer")),
        _ => None,
    }
}

fn read_notice(tab: &ChatTab, is_visible: bool) -> Option<String> {
    let name = tab.find_name();
    let mut live = tab.live();
    let latest = std::mem::take(&mut live.notices).pop();
    live.is_seen |= is_visible;
    match is_visible {
        true => None,
        false => describe_notice(&name, &latest?),
    }
}

impl TabHost {
    pub fn take_alerts(&self, visible: &[u64]) -> Vec<String> {
        let alerts: Vec<String> = self
            .tabs
            .iter()
            .filter_map(|tab| read_notice(tab, visible.contains(&tab.id)))
            .collect();
        match self.has_alerts {
            true => alerts,
            false => Vec::new(),
        }
    }

    fn describe_tab(&self, tab: &ChatTab) -> String {
        let name = tab.find_name();
        let state = tab.live().state.clone();
        build_sequence(&state, &name, &self.marks)
    }

    fn find_ring(&self) -> String {
        let leading = self.find_most_urgent().or(self.selected);
        let described = leading
            .and_then(|id| self.find(id))
            .map_or_else(String::new, |tab| self.describe_tab(tab));
        let ring = described.split_inclusive('\u{7}').next();
        ring.unwrap_or("\u{1b}]9;4;0;0\u{7}").to_string()
    }

    pub fn build_window_signals(&self, is_home: bool) -> String {
        if !self.has_window_titles {
            return String::new();
        }
        let selected = self.selected.and_then(|id| self.find(id));
        let title = match selected.filter(|_| !is_home) {
            Some(tab) => self
                .describe_tab(tab)
                .split_inclusive('\u{7}')
                .nth(1)
                .unwrap_or_default()
                .to_string(),
            None => "\u{1b}]2;Claude Launcher\u{7}".to_string(),
        };
        format!("{}{title}", self.find_ring())
    }
}
