use std::path::Path;

use super::folders::FolderList;
use super::organize_keys::load_organization;
use super::run::reload_chats;
use super::saved_tabs::load_tab_sets;
use super::{Outcome, Picker};
use crate::chats::Chat;
use crate::features::account_switch::{Reason, SwitchAnswer};
use crate::features::chat_tabs::host::TabHost;
use crate::features::popups::{Popup, PopupKind};
use crate::features::tools::list_screen::Stage;
use crate::features::tools::search_screen::search_every_chat;
use crate::features::tools::text_input::ask_path;
use crate::features::tools::{
    HomeTool, ToolScene, ToolsEnd, run_chat_tools, run_home_tool, show_profiles,
};
use crate::log::log_event;
use crate::profiles::{remember_choice, remember_leaving_at_limit};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

#[allow(clippy::too_many_arguments)]
pub(super) fn open_tools(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &TabHost,
    (colors, painter): (&Colors, &Painter),
    words: Option<String>,
) -> Option<Outcome> {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    let scene = ToolScene {
        chats,
        tabs,
        launcher_dir,
    };
    let chat = picker
        .find_selected_chat()
        .filter(|_| !picker.is_folder_view)
        .and_then(|index| chats.get(index));
    let end = match (words, chat) {
        (Some(words), _) => search_every_chat(&mut stage, &scene, &words),
        (None, Some(chat)) => run_chat_tools(&mut stage, &scene, chat),
        (None, None) => search_every_chat(&mut stage, &scene, ""),
    };
    settle_tools_end(picker, chats, launcher_dir, end)
}

pub(super) fn open_home_tool(
    session: &mut Session,
    chats: &[Chat],
    selected: Option<usize>,
    (launcher_dir, tabs): (&Path, &TabHost),
    (colors, painter): (&Colors, &Painter),
    tool: HomeTool,
) -> ToolsEnd {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    let scene = ToolScene {
        chats,
        tabs,
        launcher_dir,
    };
    let chat = selected.and_then(|index| chats.get(index));
    run_home_tool(&mut stage, &scene, chat, tool)
}

pub(super) fn settle_tools_end(
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    end: ToolsEnd,
) -> Option<Outcome> {
    match end {
        ToolsEnd::Closed => {}
        ToolsEnd::Notice(text) => picker.show_notice(&text),
        ToolsEnd::Problem(text) => picker.show_error(text),
        ToolsEnd::Reload(text) => {
            picker.show_notice(&text);
            reload_chats(chats, launcher_dir);
            picker.organization = load_organization(launcher_dir, chats);
            picker.tab_sets = load_tab_sets(launcher_dir, chats);
            picker.refresh_hits(chats);
        }
        ToolsEnd::Start(outcome) => return Some(outcome),
    }
    None
}

pub(super) fn answer_account_switch(
    session: &mut Session,
    tabs: &mut TabHost,
    (colors, painter): (&Colors, &Painter),
    answer: SwitchAnswer,
) -> Option<Outcome> {
    let offer = tabs.account_switch.offer()?.clone();
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    if answer == SwitchAnswer::Asked {
        let end = show_profiles(&mut stage, &tabs.launcher_dir, None, Some(&offer))
            .unwrap_or_else(ToolsEnd::Problem);
        return match end {
            ToolsEnd::Start(outcome) => {
                remember_leaving_at_limit(true);
                Some(outcome)
            }
            ToolsEnd::Problem(text) => {
                tabs.popups.show(Popup::new(PopupKind::Problem, &text));
                None
            }
            _ => {
                tabs.account_switch.refuse();
                tabs.account_switch.check_soon(false);
                None
            }
        };
    }
    if offer.reason == Reason::Chosen {
        let _ = remember_choice(&offer.to.dir);
    }
    remember_leaving_at_limit(matches!(offer.reason, Reason::Full(_)));
    log_event(
        &tabs.launcher_dir,
        &format!("profile_switch reason={:?}", offer.reason),
    );
    Some(Outcome::InProfile {
        dir: offer.to.dir,
        next: None,
    })
}

pub(super) fn ask_new_folder(
    session: &mut Session,
    picker: &Picker,
    chat: &Chat,
    (colors, painter): (&Colors, &Painter),
) -> Option<Outcome> {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: chat.title.clone(),
    };
    let mut typed = chat.dir.clone();
    let mut problem = format!("The folder of this chat is not at {typed} any more.");
    loop {
        let lines = [problem, "Where is it now?".to_string()];
        typed = ask_path(
            &mut stage,
            "Find the folder",
            &lines,
            &typed,
            FolderList::new(),
        )?;
        match picker.open_in_new_folder(chat, &typed) {
            Ok(outcome) => return Some(outcome),
            Err(reason) => problem = reason,
        }
    }
}
