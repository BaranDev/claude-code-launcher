use super::{Picker, strip_scope_tokens};
use crate::features::popups::{Popup, PopupKind};

impl Picker {
    pub(super) fn show_error(&mut self, text: String) {
        self.message = Some(text);
        self.message_kind = PopupKind::Problem;
        self.is_message_lasting = false;
        self.create_target = None;
        self.delete_target = None;
    }

    pub(super) fn is_busy(&self) -> bool {
        let has_typed = !strip_scope_tokens(&self.query).is_empty();
        has_typed || self.is_asking() || self.is_renaming() || self.is_actions_open()
    }

    pub(super) fn drop_questions(&mut self) -> bool {
        let had_question = self.is_asking() || self.is_renaming();
        if self.is_asking() {
            self.message = None;
        }
        self.rename = None;
        self.create_target = None;
        self.delete_target = None;
        had_question
    }

    pub(super) fn show_notice(&mut self, text: &str) {
        self.show_error(text.to_string());
        self.message_kind = PopupKind::Done;
    }

    pub(super) fn show_warning(&mut self, text: String) {
        self.show_error(text);
        self.message_kind = PopupKind::Attention;
    }

    pub(super) fn show_lasting_error(&mut self, text: String) {
        self.show_error(text);
        self.is_message_lasting = true;
    }

    pub(super) fn take_popup(&mut self) -> Option<Popup> {
        if self.is_asking() || self.is_message_lasting {
            return None;
        }
        let text = self.message.take()?;
        Some(Popup::new(self.message_kind, &text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_becomes_a_popup_and_a_lasting_one_stays() {
        let mut picker = Picker::new();
        assert_eq!(picker.take_popup(), None);
        picker.show_notice("renamed");
        let popup = picker.take_popup().unwrap();
        assert_eq!(
            (popup.kind, popup.text.as_str()),
            (PopupKind::Done, "Renamed")
        );
        assert_eq!(picker.message, None);
        picker.show_lasting_error("log in".to_string());
        assert_eq!(picker.take_popup(), None);
        assert!(picker.message.is_some());
        picker.show_error("folder is gone".to_string());
        assert_eq!(picker.take_popup().unwrap().kind, PopupKind::Problem);
    }
}
