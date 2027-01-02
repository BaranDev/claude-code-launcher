use std::fs;
use std::path::{Path, PathBuf};

use super::aside::is_present;
use super::uninstall::{describe_failure, remove_dir_if_present, remove_file_if_present};
use crate::chats::trash::list_trashed_chats;
use crate::features::tab_status::global::{has_launcher_changes, remove_global_hooks};
use crate::settings::Settings;
use crate::skills::text_skill::TextSkill;
use crate::skin::skill::{list_our_skill_folders, remove_skill};

pub struct ClaudeFolder {
    pub claude_dir: PathBuf,
    pub launcher_dir: PathBuf,
    pub should_remove_title_env: bool,
}

impl ClaudeFolder {
    pub fn read(claude_dir: &Path) -> ClaudeFolder {
        let launcher_dir = claude_dir.join("launcher");
        let settings = Settings::load(&launcher_dir, claude_dir);
        ClaudeFolder {
            claude_dir: claude_dir.to_path_buf(),
            launcher_dir,
            should_remove_title_env: settings.added_title_env,
        }
    }

    fn find_settings_side_files(&self) -> [PathBuf; 2] {
        [
            self.claude_dir.join("settings.json.launcher-backup"),
            self.claude_dir.join("settings.json.launcher-tmp"),
        ]
    }

    fn has_hooks(&self) -> bool {
        has_launcher_changes(&self.claude_dir, self.should_remove_title_env)
    }

    pub fn list_leftovers(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.has_hooks() {
            let settings = self.claude_dir.join("settings.json");
            lines.push(format!("tab status hooks in {}", settings.display()));
        }
        let side_files = self.find_settings_side_files();
        let present_side_files = side_files.iter().filter(|path| is_present(path));
        lines.extend(present_side_files.map(|path| path.display().to_string()));
        if is_present(&self.launcher_dir) {
            let folder = self.launcher_dir.display();
            lines.push(format!("{folder} (settings, skins, saved tabs, cache)"));
        }
        let undo_dir = self.launcher_dir.join("undo");
        if fs::read_dir(&undo_dir).is_ok_and(|mut entries| entries.next().is_some()) {
            lines.push("the copies that Undo changes keeps".to_string());
        }
        match list_trashed_chats(&self.launcher_dir).len() {
            0 => {}
            1 => lines.push("1 deleted chat you could still bring back".to_string()),
            count => lines.push(format!("{count} deleted chats you could still bring back")),
        }
        let mut skill_folders = list_our_skill_folders(&self.claude_dir);
        let text_skills = TextSkill::ALL.iter();
        skill_folders.extend(text_skills.filter_map(|skill| skill.find(&self.claude_dir)));
        let skills = skill_folders.iter();
        lines.extend(skills.map(|folder| format!("skill in {}", folder.display())));
        lines
    }

    pub fn remove_settings_and_skills(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let removed = remove_global_hooks(&self.claude_dir, self.should_remove_title_env);
        let settings = fs::read_to_string(self.claude_dir.join("settings.json"));
        let may_have_hooks = settings.is_ok_and(|text| text.contains("claude-launcher"));
        let problem = removed.err().filter(|_| may_have_hooks);
        errors.extend(problem.map(|reason| format!("the tab status hooks stayed, {reason}")));
        for path in self.find_settings_side_files() {
            let removed = remove_file_if_present(&path);
            errors.extend(removed.err().map(|error| describe_failure(&path, error)));
        }
        errors.extend(remove_skill(&self.claude_dir).err());
        let text_skills = TextSkill::ALL.iter();
        errors.extend(text_skills.filter_map(|skill| skill.remove(&self.claude_dir).err()));
        errors
    }

    pub fn remove_everything(&self) -> Vec<String> {
        let mut errors = self.remove_settings_and_skills();
        let removed = remove_dir_if_present(&self.launcher_dir);
        let failure = removed
            .err()
            .map(|error| describe_failure(&self.launcher_dir, error));
        errors.extend(failure);
        errors
    }
}

pub fn list_other_folders(home: &Path, claude_dir: &Path) -> Vec<ClaudeFolder> {
    let Ok(entries) = fs::read_dir(home) else {
        return Vec::new();
    };
    let is_claude_name = |name: &str| name == ".claude" || name.starts_with(".claude-");
    let mut folders: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| is_claude_name(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .filter(|folder| folder != claude_dir)
        .filter(|folder| folder.join("launcher").join("settings.toml").is_file())
        .collect();
    folders.sort();
    folders
        .iter()
        .map(|folder| ClaudeFolder::read(folder))
        .collect()
}
