use std::path::Path;

use super::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use super::menu::ToolsEnd;
use super::text_input::ask_text;
use crate::chats::Chat;
use crate::clipboard::copy_text;
use crate::open_url::open_in_text_editor;
use crate::skills::library::{SkillInfo, list_own_skills, list_plugin_skills};
use crate::skills::plugin::{PLUGIN, find_our_skill_dir};
use crate::skills::{OUR_SKILLS, OurSkill};
use crate::text::{clip, fold_case};

const TITLE: &str = "Skills";

pub enum ShelfItem {
    Ours(&'static OurSkill, bool),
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
            ShelfItem::Ours(_, true) => "added      ",
            ShelfItem::Ours(_, false) => "not added  ",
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

pub type Shelf = (&'static str, Vec<ShelfItem>);

pub fn list_shelves(claude_dir: &Path, project: Option<&Path>, words: &str) -> Vec<Shelf> {
    let ours = OUR_SKILLS.iter().map(|skill| {
        let file = find_our_skill_dir(claude_dir, skill.name).join("SKILL.md");
        ShelfItem::Ours(skill, file.is_file())
    });
    let wrap = |skills: Vec<SkillInfo>| skills.into_iter().map(ShelfItem::Theirs).collect();
    let project_skills = project.map(|folder| list_own_skills(&folder.join(".claude")));
    let mut shelves: Vec<Shelf> = vec![
        ("FROM CLAUDE LAUNCHER", ours.collect()),
        ("IN THIS FOLDER", wrap(project_skills.unwrap_or_default())),
        ("YOURS", wrap(list_own_skills(claude_dir))),
        ("FROM YOUR PLUGINS", wrap(list_plugin_skills(claude_dir))),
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
        let heading = std::iter::once(ListEntry::heading(*name));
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
    (skill, is_added): (&OurSkill, bool),
) -> Result<Option<ToolsEnd>, String> {
    let copy = ListEntry::new("Copy its name", format!("/{}", item.name()));
    let entries = match is_added {
        true => vec![
            copy,
            ListEntry::new("Remove it", "you can add it again any time"),
        ],
        false => vec![ListEntry::new("Add it", "new chats can use it")],
    };
    let name = item.name();
    let screen = ListScreen::new(&name, vec![item.about().to_string()], entries);
    let ListEnd::Picked(index) = run_list(stage, &screen, 0) else {
        return Ok(None);
    };
    match (is_added, index) {
        (true, 0) => return copy_name(item),
        (true, _) => (skill.remove)(claude_dir)?,
        (false, _) => {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            (skill.install)(claude_dir, &exe)?;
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
        ShelfItem::Ours(skill, is_added) => {
            return open_our_skill(stage, claude_dir, item, (skill, *is_added));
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
