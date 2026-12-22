use super::actions_list::list_settings_actions;
use super::setup_rows::SetupRow;
use super::setup_view::{SetupSource, push_setup_rows, start_choice_line};
use super::skin_chat::is_wide_message;
use super::skin_editor_rows::{push_create_row, push_new_skin_rows, push_skin_chat_row};
use super::{SUBJECT, SettingsInput};
use crate::chats::retention::read_keep_limit;
use crate::color::Rgb;
use crate::features::actions::{describe_bar, list_bar_items};
use crate::features::chat_tabs::open::find_missing_part;
use crate::features::panel::{
    Footer, PlacedBox, Rows, Window, box_width, is_too_small, place_box, place_too_small_message,
};
use crate::skin::SkinEntry;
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

    fn push_setup(&mut self, list: &[SetupRow]) {
        let source = SetupSource {
            model: self.input.model,
            is_animated: self.input.settings.animations,
            is_chat_skin: self.input.settings.chat_skin,
            is_update_check: self.input.settings.update_check,
            page_size: self.input.settings.page_size,
            keep_days: read_keep_limit(&self.input.model.env.claude_dir).days,
            has_usage_limits: self.input.settings.usage_limits,
            has_chat_tabs: self.input.settings.chat_tabs,
            has_chat_alerts: self.input.settings.chat_alerts,
            has_companion: self.input.settings.companion,
            missing_for_tabs: self
                .input
                .settings
                .chat_tabs
                .then(|| find_missing_part(self.input.settings.chat_skin))
                .flatten(),
            skin: self.input.active_skin,
        };
        push_setup_rows(
            &mut self.rows,
            self.input.painter,
            self.input.colors,
            &source,
            (list, self.selected),
        );
    }

    fn push_skins(&mut self, first_row: usize) {
        let colors = self.input.colors;
        self.rows.push_heading("Skins");
        if self.input.skins.is_empty() {
            self.rows.push_text(colors.dim, "  no skins found");
        }
        for (index, entry) in self.input.skins.iter().enumerate() {
            self.push_skin(first_row + index, entry);
        }
        let create_row = first_row + self.input.skins.len();
        push_create_row(&mut self.rows, colors, create_row == self.selected);
        if let Some(flow) = self.input.new_skin {
            push_new_skin_rows(&mut self.rows, colors, flow);
        }
        push_skin_chat_row(&mut self.rows, colors, create_row + 1 == self.selected);
    }

    fn push_skin(&mut self, row: usize, entry: &SkinEntry) {
        let colors = self.input.colors;
        let mut line = start_choice_line(&mut self.rows, colors, row == self.selected);
        line.push(&self.style(colors.text), &entry.name);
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
            line.push(&self.style(colors.label), "  active");
        }
        self.rows.push_line(line);
        let Some(issue) = entry.issues.first() else {
            return;
        };
        let mark = format!("    {} ", self.rows.glyph(Mark::Fail));
        self.rows
            .push_wrapped(colors.accent, &mark, &issue.to_string());
    }

    fn build(mut self) -> Rows<'a> {
        let list = self.input.model.list_panel_rows();
        self.push_setup(&list);
        self.rows.push_blank();
        self.push_skins(list.len());
        self.push_wide_message();
        self.rows
    }

    fn push_wide_message(&mut self) {
        let Some(message) = self.input.message else {
            return;
        };
        if !is_wide_message(message, self.rows.width) {
            return;
        }
        self.rows.push_blank();
        for part in crate::text::wrap(message, self.rows.width, 4) {
            self.rows.push_text(self.input.colors.accent, &part);
        }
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
    let rows = PanelBuilder::new(input, size, selected).build();
    let settings_bar = describe_bar(&list_bar_items(&list_settings_actions()));
    let footer = match input
        .message
        .filter(|message| !is_wide_message(message, inner_width(size.0)))
    {
        Some(message) => Footer {
            text: message,
            color: input.colors.accent,
        },
        None => Footer {
            text: &settings_bar,
            color: input.colors.dim,
        },
    };
    place_box(
        input.painter,
        input.colors,
        size,
        " Settings ",
        &rows,
        Window::Follow,
        &footer,
    )
}

fn inner_width(columns: usize) -> usize {
    box_width(columns).saturating_sub(4)
}
