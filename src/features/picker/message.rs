use std::time::{Duration, Instant};

use super::Picker;

impl Picker {
    pub(super) fn show_error(&mut self, text: String) {
        self.message = Some(text);
        self.is_notice = false;
        self.message_ends_at = Some(Instant::now() + Duration::from_secs(8));
    }

    pub(super) fn show_notice(&mut self, text: &str) {
        self.show_error(text.to_string());
        self.is_notice = true;
    }

    pub(super) fn show_lasting_error(&mut self, text: String) {
        self.show_error(text);
        self.message_ends_at = None;
    }

    pub(super) fn drop_old_message(&mut self, now: Instant) -> bool {
        let is_over = self.message_ends_at.is_some_and(|end| now >= end);
        if !is_over || self.message.is_none() || self.is_asking() {
            return false;
        }
        self.message = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_goes_away_after_a_while_and_a_lasting_one_stays() {
        let now = Instant::now();
        let later = now + Duration::from_secs(9);
        let mut picker = Picker::new();
        picker.show_notice("renamed");
        assert!(!picker.drop_old_message(now));
        assert!(picker.message.is_some());
        assert!(picker.drop_old_message(later));
        assert!(picker.message.is_none());
        assert!(!picker.drop_old_message(later));
        picker.show_lasting_error("log in".to_string());
        assert!(!picker.drop_old_message(later));
        assert!(picker.message.is_some());
    }
}
