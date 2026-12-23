use std::path::PathBuf;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::{ToolScene, ToolsEnd};
use super::reader_screen::find_target_dir;
use super::saved_menu::describe_place;
use super::text_input::draw_wait;
use crate::app::find_home_dir;
use crate::chats::{Chat, format_size};
use crate::pack::{PackSource, PackWhat, name_item, plan_pack, write_pack};
use crate::profiles::has_own_config_dir;

const TITLE: &str = "Transfer";

pub fn find_pack_source(scene: &ToolScene) -> Result<PackSource, String> {
    let home = find_home_dir().ok_or_else(|| "could not find your home folder".to_string())?;
    let claude_dir = scene.launcher_dir.parent().unwrap_or(scene.launcher_dir);
    let has_config_dir = has_own_config_dir();
    Ok(PackSource::find(
        claude_dir,
        scene.launcher_dir,
        &home,
        has_config_dir,
    ))
}

pub fn build_pack_name(what: &PackWhat, today: jiff::civil::Date) -> String {
    let name = match what {
        PackWhat::Setup => "claude-setup",
        PackWhat::OneChat(_) => "claude-chat",
        PackWhat::SetupAndChats(_) | PackWhat::Everything => "claude-everything",
    };
    format!("{name}-{today}")
}

fn find_free_file(name: &str) -> Result<PathBuf, String> {
    let dir = find_target_dir()?;
    (1..1000)
        .map(|number| match number {
            1 => dir.join(format!("{name}.tar.gz")),
            _ => dir.join(format!("{name}-{number}.tar.gz")),
        })
        .find(|file| !file.exists())
        .ok_or_else(|| "too many files with this name".to_string())
}

fn count_keys(count: usize) -> String {
    match count {
        1 => "1 key is".to_string(),
        count => format!("{count} keys are"),
    }
}

fn describe_plan(chat_count: usize, total_bytes: u64, blanked: &[String]) -> Vec<String> {
    let chats = match chat_count {
        0 => "No chats".to_string(),
        1 => "1 chat".to_string(),
        count => format!("{count} chats"),
    };
    let mut intro = vec![format!(
        "{chats}, less than {} in all.",
        format_size(total_bytes)
    )];
    if chat_count > 0 {
        intro.push(
            "Chats can have passwords or private text in them. Keep this file private.".to_string(),
        );
    }
    if !blanked.is_empty() {
        intro.push(format!(
            "Your login is never inside. {} left out, listed below.",
            count_keys(blanked.len())
        ));
    }
    intro
}

fn pack(stage: &mut Stage, scene: &ToolScene, what: PackWhat) -> ToolsEnd {
    draw_wait(stage, TITLE, "Counting files...".to_string());
    let prepared = find_pack_source(scene).and_then(|source| {
        let name = build_pack_name(&what, jiff::Zoned::now().date());
        Ok((source, find_free_file(&name)?))
    });
    let (source, target) = match prepared {
        Ok(prepared) => prepared,
        Err(problem) => return ToolsEnd::Problem(problem),
    };
    let plan = plan_pack(&source, scene.chats, &what);
    let mut entries = vec![ListEntry::new("Save the file", "")];
    if !plan.blanked.is_empty() {
        entries.push(ListEntry::heading("Passwords and keys left out"));
        entries.extend(plan.blanked.iter().map(|key| ListEntry::new(key, "")));
    }
    if !plan.skipped_links.is_empty() {
        entries.push(ListEntry::heading("Links to other places left out"));
        let links = plan.skipped_links.iter();
        entries.extend(links.map(|name| ListEntry::new(name_item(name), "")));
    }
    let mut intro = describe_plan(plan.chat_count, plan.total_bytes, &plan.blanked);
    intro.push(format!("It goes to {}", target.display()));
    let screen = ListScreen::new(TITLE, intro, entries);
    let mut selected = 0;
    loop {
        match run_list(stage, &screen, selected) {
            ListEnd::Picked(0) => break,
            ListEnd::Picked(index) => selected = index,
            ListEnd::Key(..) | ListEnd::Closed => return ToolsEnd::Closed,
        }
    }
    draw_wait(stage, TITLE, "Saving the file...".to_string());
    match write_pack(&source, &plan, &target) {
        Ok(bytes) => ToolsEnd::Notice(format!(
            "Saved as {}, {}",
            describe_place(&target),
            format_size(bytes)
        )),
        Err(problem) => ToolsEnd::Problem(problem),
    }
}

pub fn pack_one_chat(stage: &mut Stage, scene: &ToolScene, chat: &Chat) -> ToolsEnd {
    pack(stage, scene, PackWhat::OneChat(chat.id.clone()))
}

pub fn pack_everything(stage: &mut Stage, scene: &ToolScene) -> ToolsEnd {
    let recent_limit = jiff::Timestamp::now().as_millisecond() - 30 * 86_400_000;
    let recent: Vec<String> = scene
        .chats
        .iter()
        .filter(|chat| chat.ts_ms >= recent_limit)
        .map(|chat| chat.id.clone())
        .collect();
    let screen = ListScreen::new(
        TITLE,
        vec!["What do you want to take with you?".to_string()],
        vec![
            ListEntry::new("Skills and settings", "no chats"),
            ListEntry::new(
                "Skills, settings and recent chats",
                format!("{} chats from the last 30 days", recent.len()),
            ),
            ListEntry::new(
                "Everything",
                format!("skills, settings and all {} chats", scene.chats.len()),
            ),
        ],
    );
    let what = match run_list(stage, &screen, 0) {
        ListEnd::Picked(0) => PackWhat::Setup,
        ListEnd::Picked(1) => PackWhat::SetupAndChats(recent),
        ListEnd::Picked(_) => PackWhat::Everything,
        _ => return ToolsEnd::Closed,
    };
    pack(stage, scene, what)
}
