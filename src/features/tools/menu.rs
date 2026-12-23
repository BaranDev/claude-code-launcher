use std::path::Path;

use super::answer::{can_answer, send_answer};
use super::changes::show_changes;
use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::pack_screen::{pack_everything, pack_one_chat};
use super::profile_screen::show_profiles;
use super::reader_screen::{copy_chat, export_chat, read_chat_on_screen};
use super::search_screen::search_every_chat;
use super::undo_screen::run_undo;
use super::unpack_screen::unpack_file;
use crate::chats::{Chat, format_size};
use crate::clipboard::copy_text;
use crate::features::chat_tabs::host::TabHost;
use crate::features::details::format_local_time;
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
    TryIdea,
    Fork,
    Worktree,
    Share,
    Save,
    Copy,
    PackChat,
    Search,
    Accounts,
    Move,
    PackAll,
    Unpack,
    Cost,
    Details,
    SearchSkill,
}

fn describe_tool(tool: Tool) -> (&'static str, &'static str) {
    match tool {
        Tool::Read => ("Read it", "the whole conversation, start to end"),
        Tool::Answer => ("Send a message", "without opening the chat"),
        Tool::Undo => ("Undo changes", "put your files back how they were"),
        Tool::Changes => ("See what changed", "every file, before and after"),
        Tool::TryIdea => ("Try another idea", "in a copy, the original stays"),
        Tool::Fork => ("Copy this chat", "goes on from here, in a new chat"),
        Tool::Worktree => (
            "Copy the project",
            "a new chat, your files stay as they are",
        ),
        Tool::Share => ("Save or share", "as a document, or a file for a teammate"),
        Tool::Save => ("Save as a document", "open it in any editor, or print it"),
        Tool::Copy => ("Copy to clipboard", "paste it into a mail or a message"),
        Tool::PackChat => ("Pack for a teammate", "they can continue the chat"),
        Tool::Search => (
            "Search all chats",
            "find a word in any chat, also in answers",
        ),
        Tool::Accounts => ("Accounts", "work and home, each with its own chats"),
        Tool::Move => ("Move to another computer", "take your setup with you"),
        Tool::PackAll => ("Pack this computer", "your setup and chats in one file"),
        Tool::Unpack => ("Unpack a file", "bring a setup or a chat here"),
        Tool::Cost => ("What did it cost?", "an estimate for this chat"),
        Tool::Details => ("Show details", "folder, branch, model, size"),
        Tool::SearchSkill => ("Let Claude search too", "new chats can look into old ones"),
    }
}

fn is_about_chat(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Search
            | Tool::SearchSkill
            | Tool::Accounts
            | Tool::Move
            | Tool::PackAll
            | Tool::Unpack
    )
}

type ToolGroup = (&'static str, Vec<Tool>);

fn list_chat_tools(chat: &Chat, tabs: &TabHost) -> Vec<Tool> {
    let mut tools = vec![Tool::Read];
    if can_answer(tabs, chat) {
        tools.push(Tool::Answer);
    }
    if Path::new(&chat.dir).is_dir() {
        tools.extend([Tool::Undo, Tool::Changes, Tool::TryIdea]);
    }
    tools.push(Tool::Share);
    tools
}

fn list_groups(chat: Option<&Chat>, tabs: &TabHost) -> Vec<ToolGroup> {
    let everything = ("EVERYTHING", vec![Tool::Search, Tool::Accounts, Tool::Move]);
    match chat {
        Some(chat) => vec![
            ("THIS CHAT", list_chat_tools(chat, tabs)),
            everything,
            ("MORE", vec![Tool::Cost, Tool::Details, Tool::SearchSkill]),
        ],
        None => vec![everything, ("MORE", vec![Tool::SearchSkill])],
    }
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
        (Tool::Search, _) => search_every_chat(stage, scene, ""),
        (Tool::SearchSkill, _) => add_search_skill(scene.launcher_dir),
        (Tool::Move, _) => run_menu(
            stage,
            scene,
            chat,
            tool,
            "One file has everything. Your login is never inside.",
            &[("", vec![Tool::PackAll, Tool::Unpack])],
        ),
        (Tool::PackAll, _) => pack_everything(stage, scene),
        (Tool::Unpack, _) => unpack_file(stage, scene),
        (Tool::Accounts, chat) => {
            show_profiles(stage, scene.launcher_dir, chat).unwrap_or_else(ToolsEnd::Problem)
        }
        (_, None) => ToolsEnd::Closed,
        (Tool::Read, Some(chat)) => read_chat_on_screen(stage, chat, None, None),
        (Tool::Answer, Some(chat)) => send_answer(stage, scene.tabs, chat),
        (Tool::Undo, Some(chat)) => run_undo(stage, scene, chat),
        (Tool::Changes, Some(chat)) => show_changes(stage, chat),
        (Tool::TryIdea, Some(_)) => run_menu(
            stage,
            scene,
            chat,
            tool,
            "This chat and its files stay as they are.",
            &[("", vec![Tool::Fork, Tool::Worktree])],
        ),
        (Tool::Fork, Some(chat)) => ToolsEnd::Start(Outcome::Fork {
            dir: chat.dir.clone(),
            id: chat.id.clone(),
        }),
        (Tool::Worktree, Some(chat)) => ToolsEnd::Start(Outcome::Worktree {
            dir: chat.dir.clone(),
        }),
        (Tool::Share, Some(_)) => run_menu(
            stage,
            scene,
            chat,
            tool,
            "Your chat stays here. This only makes a copy.",
            &[("", vec![Tool::Save, Tool::Copy, Tool::PackChat])],
        ),
        (Tool::Save, Some(chat)) => export_chat(stage, chat),
        (Tool::Copy, Some(chat)) => copy_chat(chat),
        (Tool::Cost, Some(chat)) => {
            let usage = count_usage(&list_parts(chat));
            ToolsEnd::Notice(format!("{} used {}.", chat.title, describe_usage(&usage)))
        }
        (Tool::Details, Some(chat)) => show_details(stage, chat),
        (Tool::PackChat, Some(chat)) => pack_one_chat(stage, scene, chat),
    }
}

fn list_details(chat: &Chat) -> Vec<ListEntry> {
    let unknown = || "unknown".to_string();
    let facts = [
        ("Folder", chat.dir.clone()),
        ("Branch", chat.branch.clone().unwrap_or_else(unknown)),
        ("Model", chat.model.clone().unwrap_or_else(unknown)),
        ("Last used", format_local_time(chat.ts_ms)),
        ("Messages", chat.count.to_string()),
        ("Size", format_size(chat.size)),
        ("Session", chat.id.clone()),
    ];
    facts
        .map(|(name, value)| ListEntry::new(name, value))
        .into()
}

fn show_details(stage: &mut Stage, chat: &Chat) -> ToolsEnd {
    let intro = vec!["You never need these to use the chat.".to_string()];
    let screen = ListScreen {
        enter_label: "copy",
        ..ListScreen::new("Details", intro, list_details(chat))
    };
    let ListEnd::Picked(index) = run_list(stage, &screen, 0) else {
        return ToolsEnd::Closed;
    };
    let fact = &screen.entries[index];
    match copy_text(&fact.note) {
        Ok(()) => ToolsEnd::Notice(format!("{} copied, paste it anywhere", fact.label)),
        Err(problem) => ToolsEnd::Problem(problem),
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

fn list_rows(groups: &[ToolGroup]) -> Vec<Option<Tool>> {
    groups
        .iter()
        .flat_map(|(name, tools)| {
            let heading = (!name.is_empty()).then_some(None);
            heading.into_iter().chain(tools.iter().copied().map(Some))
        })
        .collect()
}

fn list_entries(groups: &[ToolGroup]) -> Vec<ListEntry> {
    let mut names = groups.iter().map(|(name, _)| *name);
    list_rows(groups)
        .into_iter()
        .map(|row| match row {
            Some(tool) => {
                let (label, note) = describe_tool(tool);
                ListEntry::new(label, note)
            }
            None => ListEntry::heading(names.next().unwrap_or_default()),
        })
        .collect()
}

fn pick_tools(
    stage: &mut Stage,
    scene: &ToolScene,
    chat: Option<&Chat>,
    title: &str,
    intro: &str,
    groups: &[ToolGroup],
) -> ToolsEnd {
    let rows = list_rows(groups);
    let screen = ListScreen::new(title, vec![intro.to_string()], list_entries(groups));
    let path = stage.path.clone();
    let mut selected = 0;
    while let ListEnd::Picked(index) = run_list(stage, &screen, selected) {
        selected = index;
        let Some(tool) = rows.get(index).copied().flatten() else {
            continue;
        };
        stage.path = chat
            .filter(|_| is_about_chat(tool))
            .map_or_else(String::new, |chat| chat.title.clone());
        let end = run_tool(stage, scene, chat, tool);
        stage.path.clone_from(&path);
        if end != ToolsEnd::Closed {
            return end;
        }
    }
    ToolsEnd::Closed
}

fn run_menu(
    stage: &mut Stage,
    scene: &ToolScene,
    chat: Option<&Chat>,
    tool: Tool,
    intro: &str,
    groups: &[ToolGroup],
) -> ToolsEnd {
    pick_tools(stage, scene, chat, describe_tool(tool).0, intro, groups)
}

pub fn run_chat_tools(stage: &mut Stage, scene: &ToolScene, chat: &Chat) -> ToolsEnd {
    let groups = list_groups(Some(chat), scene.tabs);
    let intro = "What do you want to do with this chat?";
    pick_tools(stage, scene, Some(chat), &chat.title, intro, &groups)
}

pub fn run_home_tools(stage: &mut Stage, scene: &ToolScene) -> ToolsEnd {
    let groups = list_groups(None, scene.tabs);
    let intro = "Pick a chat first to read, undo or share it.";
    pick_tools(
        stage,
        scene,
        None,
        "What do you want to do?",
        intro,
        &groups,
    )
}
