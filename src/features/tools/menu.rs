use std::path::Path;

use super::answer::{can_answer, send_answer};
use super::changes::show_changes;
use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::pack_screen::{pack_everything, pack_one_chat};
use super::profile_screen::show_profiles;
use super::reader_screen::{export_chat, read_chat_on_screen};
use super::search_screen::search_every_chat;
use super::undo_screen::run_undo;
use super::unpack_screen::unpack_file;
use crate::chats::{Chat, format_size};
use crate::features::chat_tabs::host::TabHost;
use crate::features::picker::Outcome;
use crate::log::log_event;
use crate::transcript::cost::{count_usage, describe_usage};
use crate::transcript::skill::install_search_skill;

pub struct ToolScene<'a> {
    pub chats: &'a [Chat],
    pub tabs: &'a TabHost,
    pub launcher_dir: &'a Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolsEnd {
    Closed,
    Notice(String),
    Problem(String),
    Reload(String),
    Start(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Read,
    Answer,
    Undo,
    Changes,
    Fork,
    Worktree,
    Export,
    Cost,
    PackChat,
    Search,
    SearchSkill,
    PackAll,
    Unpack,
    Profiles,
}

fn describe_tool(tool: Tool) -> ListEntry {
    let (label, note) = match tool {
        Tool::Read => ("Read", "the whole chat, also the part Claude summed up"),
        Tool::Answer => ("Send a message", "without opening the chat"),
        Tool::Undo => (
            "Undo file changes",
            "go back to before one of your messages",
        ),
        Tool::Changes => ("See file changes", "what is different from the last commit"),
        Tool::Fork => ("Fork", "a new chat that starts with this one's history"),
        Tool::Worktree => ("New chat in a worktree", "its own copy of the project"),
        Tool::Export => ("Export", "as a Markdown file"),
        Tool::Cost => ("Tokens and cost", "an estimate"),
        Tool::PackChat => ("Pack this chat", "one file for a teammate"),
        Tool::Search => ("Search inside every chat", "answers and changed files too"),
        Tool::SearchSkill => ("Let Claude search them too", "adds a small skill"),
        Tool::PackAll => ("Pack my setup", "one file to move to another computer"),
        Tool::Unpack => ("Unpack a file", "bring a setup or a chat here"),
        Tool::Profiles => ("Profiles", "several accounts, each with its own chats"),
    };
    ListEntry::new(label, note)
}

fn list_chat_tools(chat: &Chat, tabs: &TabHost) -> Vec<Tool> {
    let mut tools = vec![Tool::Read];
    if can_answer(tabs, chat) {
        tools.push(Tool::Answer);
    }
    let has_folder = Path::new(&chat.dir).is_dir();
    if has_folder {
        tools.extend([Tool::Undo, Tool::Changes, Tool::Fork, Tool::Worktree]);
    }
    tools.extend([Tool::Export, Tool::Cost, Tool::PackChat]);
    tools
}

pub fn list_parts(chat: &Chat) -> Vec<&Path> {
    chat.previous_transcripts
        .iter()
        .rev()
        .chain([&chat.transcript])
        .map(|path| path.as_path())
        .collect()
}

fn run_tool(stage: &mut Stage, scene: &ToolScene, chat: Option<&Chat>, tool: Tool) -> ToolsEnd {
    log_event(scene.launcher_dir, &format!("tool {tool:?}"));
    match (tool, chat) {
        (Tool::Search, _) => search_every_chat(stage, scene),
        (Tool::SearchSkill, _) => add_search_skill(scene.launcher_dir),
        (Tool::PackAll, _) => pack_everything(stage, scene),
        (Tool::Unpack, _) => unpack_file(stage, scene),
        (Tool::Profiles, chat) => {
            show_profiles(stage, scene.launcher_dir, chat).unwrap_or_else(ToolsEnd::Problem)
        }
        (_, None) => ToolsEnd::Closed,
        (Tool::Read, Some(chat)) => read_chat_on_screen(stage, chat, None, None),
        (Tool::Answer, Some(chat)) => send_answer(stage, scene.tabs, chat),
        (Tool::Undo, Some(chat)) => run_undo(stage, scene, chat),
        (Tool::Changes, Some(chat)) => show_changes(stage, chat),
        (Tool::Fork, Some(chat)) => ToolsEnd::Start(Outcome::Fork {
            dir: chat.dir.clone(),
            id: chat.id.clone(),
        }),
        (Tool::Worktree, Some(chat)) => ToolsEnd::Start(Outcome::Worktree {
            dir: chat.dir.clone(),
        }),
        (Tool::Export, Some(chat)) => export_chat(stage, chat),
        (Tool::Cost, Some(chat)) => {
            let usage = count_usage(&list_parts(chat));
            ToolsEnd::Notice(format!("{} used {}.", chat.title, describe_usage(&usage)))
        }
        (Tool::PackChat, Some(chat)) => pack_one_chat(stage, scene, chat),
    }
}

fn add_search_skill(launcher_dir: &Path) -> ToolsEnd {
    let claude_dir = launcher_dir.parent().unwrap_or(launcher_dir);
    let added = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|exe| install_search_skill(claude_dir, &exe));
    match added {
        Ok(file) => ToolsEnd::Notice(format!(
            "New chats can search your old ones now. The skill is in {}",
            file.display()
        )),
        Err(problem) => ToolsEnd::Problem(problem),
    }
}

fn run_menu(
    stage: &mut Stage,
    scene: &ToolScene,
    chat: Option<&Chat>,
    title: &str,
    intro: Vec<String>,
) -> ToolsEnd {
    let chat_tools = chat.map_or_else(Vec::new, |chat| list_chat_tools(chat, scene.tabs));
    let every_chat_tools = [
        Tool::Search,
        Tool::SearchSkill,
        Tool::PackAll,
        Tool::Unpack,
        Tool::Profiles,
    ];
    let mut entries: Vec<ListEntry> = chat_tools.iter().copied().map(describe_tool).collect();
    entries.push(ListEntry::heading("Every chat"));
    entries.extend(every_chat_tools.into_iter().map(describe_tool));
    let screen = ListScreen {
        title,
        intro,
        entries,
        enter_label: "open",
        keys: Vec::new(),
    };
    let mut selected = 0;
    loop {
        let ListEnd::Picked(index) = run_list(stage, &screen, selected) else {
            return ToolsEnd::Closed;
        };
        selected = index;
        let tool = chat_tools
            .get(index)
            .copied()
            .or_else(|| every_chat_tools.get(index - chat_tools.len() - 1).copied());
        let Some(tool) = tool else {
            continue;
        };
        let end = run_tool(stage, scene, chat, tool);
        if end != ToolsEnd::Closed {
            return end;
        }
    }
}

pub fn run_chat_tools(stage: &mut Stage, scene: &ToolScene, chat: &Chat) -> ToolsEnd {
    let intro = vec![format!(
        "{}, {} in {}",
        chat.title,
        format_size(chat.size),
        chat.leaf
    )];
    run_menu(stage, scene, Some(chat), "CHAT TOOLS", intro)
}

pub fn run_home_tools(stage: &mut Stage, scene: &ToolScene) -> ToolsEnd {
    run_menu(stage, scene, None, "TOOLS", Vec::new())
}
