use std::path::Path;

use super::run::reload_chats;
use super::{Outcome, Picker};
use crate::chats::Chat;
use crate::features::chat_tabs::host::TabHost;
use crate::features::tools::list_screen::Stage;
use crate::features::tools::{ToolScene, ToolsEnd, run_chat_tools, run_home_tools};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

pub(super) fn open_tools(
    session: &mut Session,
    picker: &mut Picker,
    chats: &mut Vec<Chat>,
    launcher_dir: &Path,
    tabs: &TabHost,
    (colors, painter): (&Colors, &Painter),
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
    let end = match chat {
        Some(chat) => run_chat_tools(&mut stage, &scene, chat),
        None => run_home_tools(&mut stage, &scene),
    };
    match end {
        ToolsEnd::Closed => {}
        ToolsEnd::Notice(text) => picker.show_notice(&text),
        ToolsEnd::Problem(text) => picker.show_error(text),
        ToolsEnd::Reload(text) => {
            picker.show_notice(&text);
            reload_chats(chats, launcher_dir);
            picker.refresh_hits(chats);
        }
        ToolsEnd::Start(outcome) => return Some(outcome),
    }
    None
}
