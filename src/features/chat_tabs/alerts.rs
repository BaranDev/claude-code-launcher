use std::time::Instant;

use super::host::TabHost;
use super::report::needs_answer;
use super::tab::ChatTab;
use crate::features::popups::{Popup, PopupChange, PopupKind};
use crate::features::tab_status::hook::{TabState, build_sequence};

pub fn build_alert(text: &str) -> Vec<u8> {
    let clean: String = text.chars().filter(|letter| !letter.is_control()).collect();
    format!("\u{7}\u{1b}]9;{clean}\u{7}").into_bytes()
}

fn describe_notice(notice: &TabState) -> Option<(PopupKind, &'static str)> {
    match notice {
        TabState::YourTurn => Some((PopupKind::Done, "is done")),
        TabState::Failed => Some((PopupKind::Problem, "stopped with an error")),
        state if needs_answer(state) => Some((PopupKind::Attention, "needs your answer")),
        _ => None,
    }
}

fn mentions_limit(screen: &[String]) -> bool {
    let filled = screen.iter().filter(|row| !row.trim().is_empty());
    filled
        .rev()
        .take(15)
        .any(|row| row.contains("You've hit your") && row.contains("limit"))
}

fn read_notice(tab: &ChatTab, is_visible: bool) -> Option<Popup> {
    let name = tab.find_name();
    let mut live = tab.live();
    let latest = std::mem::take(&mut live.notices).pop();
    live.is_seen |= is_visible;
    drop(live);
    let (kind, text) = describe_notice(&latest?).filter(|_| !is_visible)?;
    Some(Popup {
        title: name,
        tab: Some(tab.id),
        ..Popup::new(kind, text)
    })
}

impl TabHost {
    pub fn take_alerts(&mut self, visible: &[u64]) -> Vec<u8> {
        for id in visible {
            self.popups.forget_tab(*id);
        }
        let mut needs_check = false;
        for tab in &mut self.tabs {
            let Some(latest) = tab.live().notices.last().cloned() else {
                continue;
            };
            let is_over = matches!(latest, TabState::Failed | TabState::YourTurn);
            tab.has_hit_limit = is_over && mentions_limit(&tab.read_screen_text());
            needs_check |= tab.has_hit_limit || latest == TabState::Failed;
        }
        if needs_check {
            self.account_switch.check_soon(true);
        }
        let alerts: Vec<Popup> = self
            .tabs
            .iter()
            .filter_map(|tab| read_notice(tab, visible.contains(&tab.id)))
            .collect();
        let mut signals = Vec::new();
        for alert in alerts.into_iter().filter(|_| self.has_alerts) {
            let text = format!("{} {}", alert.title, alert.text.to_lowercase());
            signals.extend(build_alert(&text));
            self.popups.show(alert);
        }
        signals
    }

    pub fn update_popups(&mut self, (cols, rows): (u16, u16)) -> bool {
        let size = (usize::from(cols), usize::from(rows));
        let look = (&self.colors, &self.painter);
        self.popups.update(size, 2, look, Instant::now()) != PopupChange::Nothing
    }

    fn describe_tab(&self, tab: &ChatTab) -> String {
        let name = tab.find_name();
        let state = tab.live().state.clone();
        build_sequence(&state, &name, &self.marks)
    }

    fn find_ring(&self, is_home: bool) -> String {
        let leading = self.find_most_urgent(is_home).or(self.selected);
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
        format!("{}{title}", self.find_ring(is_home))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_counts_only_near_the_end_of_the_chat() {
        let limit = "You've hit your session limit · resets 5pm".to_string();
        let mut screen = vec![limit.clone(), String::new(), "❯ ".to_string()];
        assert!(mentions_limit(&screen));
        screen.splice(1..1, (0..20).map(|number| format!("later {number}")));
        assert!(!mentions_limit(&screen));
        assert!(!mentions_limit(&["the speed limit".to_string()]));
    }
}
