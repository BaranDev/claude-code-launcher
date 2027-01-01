use crate::chats::retention::read_keep_limit;
use crate::log::log_event;
use crate::settings::Settings;

use super::setup_rows::{SetupModel, SetupRow};

pub(super) fn switch_word(is_on: bool) -> String {
    match is_on {
        true => "on".to_string(),
        false => "off".to_string(),
    }
}

fn describe_setting_change(
    row: SetupRow,
    settings: &Settings,
    model: &SetupModel,
) -> Option<(&'static str, String)> {
    let change = match row {
        SetupRow::ChatSkin => ("chat_skin", switch_word(settings.chat_skin)),
        SetupRow::ChatsPerPage => ("chats_per_page", settings.page_size.to_string()),
        SetupRow::KeepChats => (
            "keep_chats_days",
            read_keep_limit(&model.env.claude_dir).days.to_string(),
        ),
        SetupRow::UsageLimits => ("usage_limits", switch_word(settings.usage_limits)),
        SetupRow::NewView => ("new_view", switch_word(settings.new_view)),
        SetupRow::Companion => ("companion", switch_word(settings.companion)),
        SetupRow::ChatAlerts => ("chat_alerts", switch_word(settings.chat_alerts)),
        SetupRow::AutoUpdate => ("update_checks", switch_word(settings.update_check)),
        SetupRow::Ccl => ("ccl", switch_word(model.wanted.ccl_on)),
        SetupRow::Profile => ("profile", switch_word(model.wanted.profile_on)),
        SetupRow::TabStatus => (
            "tab_status",
            format!("{:?}", model.wanted.tab_status).to_lowercase(),
        ),
        SetupRow::Animations
        | SetupRow::Skin
        | SetupRow::Accounts
        | SetupRow::Skills
        | SetupRow::Transfer
        | SetupRow::CheckNow
        | SetupRow::Tutorial
        | SetupRow::WhatsNew
        | SetupRow::ReportIssue
        | SetupRow::Privacy => return None,
    };
    Some(change)
}

pub(super) fn log_row_change(row: SetupRow, settings: &Settings, model: &SetupModel) {
    let Some((name, value)) = describe_setting_change(row, settings, model) else {
        return;
    };
    log_event(&model.env.launcher_dir, &format!("settings {name}={value}"));
}
