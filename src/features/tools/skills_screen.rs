use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::ToolsEnd;
use super::text_input::ask_text;
use crate::chats::{Chat, find_leaf};
use crate::clipboard::copy_text;
use crate::launch::{find_lasting_exe, find_own_exe};
use crate::open_url::open_in_text_editor;
use crate::skills::library::{SkillInfo, list_own_skills, list_plugin_skills};
use crate::skills::plugin::PLUGIN;
use crate::skills::{OUR_SKILLS, OurSkill, OurSkillState};
use crate::text::{clip, fold_case};

const TITLE: &str = "Skills";

pub enum ShelfItem {
    Ours(&'static OurSkill, OurSkillState),
    Theirs(SkillInfo),
}

impl ShelfItem {
    fn name(&self) -> String {
        match self {
            ShelfItem::Ours(skill, _) => format!("{PLUGIN}:{}", skill.name),
            ShelfItem::Theirs(skill) => skill.name.clone(),
        }
    }

    fn about(&self) -> &str {
        match self {
            ShelfItem::Ours(skill, _) => skill.about,
            ShelfItem::Theirs(skill) => &skill.about,
        }
    }

    fn describe(&self) -> ListEntry {
        let state = match self {
            ShelfItem::Ours(_, OurSkillState::Added) => "added      ",
            ShelfItem::Ours(_, OurSkillState::HasUpdate) => "has update ",
            ShelfItem::Ours(_, OurSkillState::NotAdded) => "not added  ",
            ShelfItem::Theirs(_) => "",
        };
        ListEntry::new(clip(&self.name(), 34), format!("{state}{}", self.about()))
    }

    fn has_words(&self, words: &str) -> bool {
        let text = fold_case(&format!("{} {}", self.name(), self.about()));
        fold_case(words)
            .split_whitespace()
            .all(|word| text.contains(word))
    }
}

pub type Shelf = (String, Vec<ShelfItem>);

pub fn list_shelves(claude_dir: &Path, project: Option<&Path>, words: &str) -> Vec<Shelf> {
    let ours = OUR_SKILLS
        .iter()
        .map(|skill| ShelfItem::Ours(skill, (skill.find_state)(claude_dir)));
    let wrap = |skills: Vec<SkillInfo>| skills.into_iter().map(ShelfItem::Theirs).collect();
    let project_skills = project.map(|folder| list_own_skills(&folder.join(".claude")));
    let folder_name = project.map(|folder| find_leaf(&folder.to_string_lossy()));
    let mut shelves: Vec<Shelf> = vec![
        ("FROM CLAUDE LAUNCHER".to_string(), ours.collect()),
        (
            format!("IN {}", folder_name.unwrap_or_default()),
            wrap(project_skills.unwrap_or_default()),
        ),
        ("YOURS".to_string(), wrap(list_own_skills(claude_dir))),
        (
            "FROM YOUR PLUGINS".to_string(),
            wrap(list_plugin_skills(claude_dir)),
        ),
    ];
    for (_, items) in &mut shelves {
        items.retain(|item| item.has_words(words));
    }
    shelves.retain(|(_, items)| !items.is_empty());
    shelves
}

pub fn build_shelf_screen(shelves: &[Shelf], words: &str) -> ListScreen<'static> {
    let intro = match (shelves.is_empty(), words.is_empty()) {
        (true, _) => format!("No skill has {words}."),
        (false, false) => format!("Skills with {words}."),
        (false, true) => {
            "A skill teaches Claude one job. In a chat, type / and its name.".to_string()
        }
    };
    let entries = shelves.iter().flat_map(|(name, items)| {
        let heading = std::iter::once(ListEntry::heading(name));
        heading.chain(items.iter().map(ShelfItem::describe))
    });
    ListScreen {
        enter_label: "open",
        keys: vec![('f', "find")],
        ..ListScreen::new(TITLE, vec![intro], entries.collect())
    }
}

fn find_item(shelves: &[Shelf], index: usize) -> Option<&ShelfItem> {
    let mut rows = shelves
        .iter()
        .flat_map(|(_, items)| std::iter::once(None).chain(items.iter().map(Some)));
    rows.nth(index).flatten()
}

fn copy_name(item: &ShelfItem) -> Result<Option<ToolsEnd>, String> {
    let command = format!("/{}", item.name());
    copy_text(&command)?;
    let notice = format!("{command} is copied, paste it into a chat");
    Ok(Some(ToolsEnd::Notice(notice)))
}

fn open_our_skill(
    stage: &mut Stage,
    claude_dir: &Path,
    item: &ShelfItem,
    (skill, state): (&OurSkill, OurSkillState),
) -> Result<Option<ToolsEnd>, String> {
    let first = match state {
        OurSkillState::Added => ListEntry::new("Copy its name", format!("/{}", item.name())),
        OurSkillState::HasUpdate => ListEntry::new("Update it", "replaces the one you have"),
        OurSkillState::NotAdded => ListEntry::new("Add it", "new chats can use it"),
    };
    let mut entries = vec![first];
    if state != OurSkillState::NotAdded {
        entries.push(ListEntry::new("Remove it", "you can add it again any time"));
    }
    let name = item.name();
    let screen = ListScreen::new(&name, vec![item.about().to_string()], entries);
    let ListEnd::Picked(index) = run_list(stage, &screen, 0) else {
        return Ok(None);
    };
    match (state, index) {
        (OurSkillState::Added, 0) => return copy_name(item),
        (_, 1) => (skill.remove)(claude_dir)?,
        _ => {
            let exe = find_own_exe().map_err(|error| error.to_string())?;
            (skill.install)(claude_dir, &find_lasting_exe(exe))?;
        }
    }
    Ok(None)
}

fn open_item(
    stage: &mut Stage,
    claude_dir: &Path,
    item: &ShelfItem,
) -> Result<Option<ToolsEnd>, String> {
    let info = match item {
        ShelfItem::Ours(skill, state) => {
            return open_our_skill(stage, claude_dir, item, (skill, *state));
        }
        ShelfItem::Theirs(info) => info,
    };
    let entries = vec![
        ListEntry::new("Copy its name", format!("/{}", info.name)),
        ListEntry::new("Open the file", "to read what Claude is told"),
    ];
    let screen = ListScreen::new(&info.name, vec![clip(&info.about, 600)], entries);
    match run_list(stage, &screen, 0) {
        ListEnd::Picked(0) => copy_name(item),
        ListEnd::Picked(_) => {
            open_in_text_editor(&info.file)?;
            Ok(Some(ToolsEnd::Notice(format!("Opening {}", info.name))))
        }
        ListEnd::Key(..) | ListEnd::Closed => Ok(None),
    }
}

pub fn show_skills(stage: &mut Stage, claude_dir: &Path, chat: Option<&Chat>) -> ToolsEnd {
    let project = chat
        .map(|chat| Path::new(&chat.dir))
        .filter(|folder| folder.join(".claude") != claude_dir);
    let mut words = String::new();
    let mut selected = 0;
    loop {
        let shelves = list_shelves(claude_dir, project, &words);
        let screen = build_shelf_screen(&shelves, &words);
        match run_list(stage, &screen, selected) {
            ListEnd::Picked(index) => {
                selected = index;
                let Some(item) = find_item(&shelves, index) else {
                    continue;
                };
                stage.path = TITLE.to_string();
                let end = open_item(stage, claude_dir, item);
                stage.path.clear();
                match end {
                    Ok(None) => {}
                    Ok(Some(end)) => return end,
                    Err(problem) => return ToolsEnd::Problem(problem),
                }
            }
            ListEnd::Key(..) => {
                let question = ["Which skill are you looking for?".to_string()];
                words = ask_text(stage, TITLE, &question, &words).unwrap_or_default();
                selected = 0;
            }
            ListEnd::Closed if words.is_empty() => return ToolsEnd::Closed,
            ListEnd::Closed => words.clear(),
        }
    }
}
