use super::actions_list::list_settings_actions;
use super::setup_rows::SetupRow;
use super::setup_view::{SetupSource, find_row_hint, push_setup_rows};
use super::skin_editor_rows::{
    find_flow_keys, push_create_row, push_new_skin_rows, push_skin_chat_row,
};
use super::{SUBJECT, SettingsInput};
use crate::chats::retention::read_keep_limit;
use crate::color::Rgb;
use crate::features::actions::{describe_bar, list_bar_items};
use crate::features::chat_tabs::open::find_missing_part;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, is_too_small, place_box, place_too_small_message,
};
use crate::skin::{SkinEntry, label_skin};
use crate::term::Mark;

struct PanelBuilder<'a> {
    input: &'a SettingsInput<'a>,
    selected: usize,
    rows: Rows<'a>,
}

impl<'a> PanelBuilder<'a> {
    fn new(
        input: &'a SettingsInput<'a>,
        size: (usize, usize),
        selected: usize,
    ) -> PanelBuilder<'a> {
        PanelBuilder {
            input,
            selected,
            rows: Rows::new(input.painter, input.colors, size.0),
        }
    }

    fn style(&self, color: Rgb) -> String {
        self.rows.style(color)
    }

    fn push_setup(&mut self, list: &[SetupRow]) -> String {
        let source = SetupSource {
            model: self.input.model,
            is_animated: self.input.settings.animations,
            is_chat_skin: self.input.settings.chat_skin,
            is_update_check: self.input.settings.update_check,
            page_size: self.input.settings.page_size,
            keep_days: read_keep_limit(&self.input.model.env.claude_dir).days,
            has_usage_limits: self.input.settings.usage_limits,
            has_new_view: self.input.settings.new_view,
            has_chat_alerts: self.input.settings.chat_alerts,
            has_companion: self.input.settings.companion,
            missing_for_tabs: self
                .input
                .settings
                .new_view
                .then(|| find_missing_part(self.input.settings.chat_skin))
                .flatten(),
            skin: self.input.active_skin,
            has_skin_page: true,
        };
        push_setup_rows(
            &mut self.rows,
            self.input.painter,
            self.input.colors,
            &source,
            (list, self.selected),
        );
        find_row_hint(&source, list, self.selected)
    }

    fn push_skins(&mut self) {
        let colors = self.input.colors;
        if self.input.skins.is_empty() {
            self.rows.push_text(colors.dim, "  no skins found");
        }
        for (index, entry) in self.input.skins.iter().enumerate() {
            self.push_skin(index, entry);
        }
        let create_row = self.input.skins.len();
        self.rows.push_blank();
        push_create_row(&mut self.rows, colors, create_row == self.selected);
        if let Some(flow) = self.input.new_skin {
            push_new_skin_rows(&mut self.rows, colors, flow);
        }
        push_skin_chat_row(&mut self.rows, colors, create_row + 1 == self.selected);
    }

    fn push_skin(&mut self, row: usize, entry: &SkinEntry) {
        let colors = self.input.colors;
        let mut line = self.rows.start_choice(row == self.selected);
        line.push(&self.style(colors.text), label_skin(&entry.name));
        if !entry.author.is_empty() {
            line.push(&self.style(colors.dim), &format!("  by {}", entry.author));
        }
        if entry.builtin {
            line.push(&self.style(colors.dim), "  built-in");
        }
        if entry.overrides_builtin() {
            line.push(&self.style(colors.dim), "  (overrides built-in)");
        }
        if entry.name == self.input.active_skin {
            line.push(&self.style(colors.label), "  in use");
        }
        self.rows.push_line(line);
        let Some(issue) = entry.issues.first() else {
            return;
        };
        let mark = format!("  {} ", self.rows.glyph(Mark::Fail));
        self.rows
            .push_wrapped(colors.accent, &mark, &issue.to_string());
    }

    fn build(mut self) -> (Rows<'a>, String) {
        if self.input.is_in_skins {
            self.rows
                .push_about("Pick one, or make your own. Your chats stay the same.");
            self.push_skins();
            return (self.rows, String::new());
        }
        let version = env!("CARGO_PKG_VERSION");
        self.rows.push_text(
            self.input.colors.dim,
            &format!("Changes are saved right away. This is version {version}."),
        );
        let list = self.input.model.list_panel_rows();
        let hint = self.push_setup(&list);
        (self.rows, hint)
    }
}

pub fn place_settings_box(
    input: &SettingsInput,
    size: (usize, usize),
    selected: usize,
) -> PlacedBox {
    if is_too_small(size) {
        return place_too_small_message(input.painter, input.colors, size.0, SUBJECT);
    }
    let (rows, hint) = PanelBuilder::new(input, size, selected).build();
    let settings_bar = describe_bar(&list_bar_items(&list_settings_actions()));
    let (title, bar) = match input.is_in_skins {
        true => ("Settings › Skin", "Up/Down move   Enter use   Esc back"),
        false => ("Settings", &*settings_bar),
    };
    let footer = Footer {
        key_rows: 1,
        note: Some(match input.message {
            Some(message) => (message, input.colors.accent),
            None => (&hint, input.colors.text),
        }),
        keys: match input.new_skin {
            Some(flow) => find_flow_keys(flow),
            None => bar,
        },
    };
    place_box(
        input.painter,
        input.colors,
        size,
        title,
        &rows,
        Window::Follow,
        &footer,
    )
}
