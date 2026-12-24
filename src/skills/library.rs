use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::OUR_SKILLS;
use super::plugin::{PLUGIN, is_our_plugin, read_manifest};
use crate::text::remove_control_chars;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillInfo {
    pub name: String,
    pub about: String,
    pub file: PathBuf,
}

fn read_about(text: &str) -> Option<String> {
    let header = text.trim_start_matches('\u{feff}').strip_prefix("---")?;
    let mut lines = header
        .lines()
        .skip(1)
        .take_while(|line| line.trim_end() != "---");
    let first = lines.find_map(|line| line.strip_prefix("description:"))?;
    let first = Some(first.trim()).filter(|first| !first.starts_with(['>', '|']));
    let more = lines.take_while(|line| line.starts_with([' ', '\t']) || line.is_empty());
    let parts: Vec<&str> = first.into_iter().chain(more.map(str::trim)).collect();
    let about = parts.join(" ");
    let about = about.trim();
    let quoted = ['"', '\''].iter().find_map(|quote| {
        let inner = about.strip_prefix(*quote)?.strip_suffix(*quote)?;
        Some(inner.replace("\\\"", "\"").replace("''", "'"))
    });
    let about = quoted.unwrap_or_else(|| about.to_string());
    Some(remove_control_chars(&about).into_owned())
}

fn read_skill(folder: &Path, plugin: Option<&str>) -> Option<SkillInfo> {
    let file = folder.join("SKILL.md");
    let text = String::from_utf8_lossy(&fs::read(&file).ok()?).into_owned();
    let name = folder.file_name()?.to_string_lossy();
    let name = match plugin {
        Some(plugin) => format!("{plugin}:{name}"),
        None => name.into_owned(),
    };
    Some(SkillInfo {
        name: remove_control_chars(&name).into_owned(),
        about: read_about(&text).unwrap_or_default(),
        file,
    })
}

fn list_subfolders(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

fn list_skills_in(folder: &Path, plugin: Option<&str>) -> Vec<SkillInfo> {
    let folders = list_subfolders(folder);
    let own = read_skill(folder, plugin);
    let inner = folders.iter().filter_map(|path| read_skill(path, plugin));
    own.into_iter().chain(inner).collect()
}

fn list_plugin_folder(folder: &Path) -> Vec<SkillInfo> {
    let manifest = read_manifest(folder).unwrap_or_default();
    let fallback = folder.file_name().unwrap_or_default().to_string_lossy();
    let name = manifest["name"].as_str().unwrap_or(&fallback);
    let more = match &manifest["skills"] {
        Value::String(path) => vec![path.as_str()],
        Value::Array(paths) => paths.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let mut skills = list_skills_in(&folder.join("skills"), Some(name));
    for path in more {
        skills.extend(list_skills_in(&folder.join(path), Some(name)));
    }
    skills
}

fn list_folder_or_plugin(folder: &Path) -> Vec<SkillInfo> {
    if read_manifest(folder).is_some() {
        return list_plugin_folder(folder);
    }
    if folder.ends_with("synced") {
        let accounts = list_subfolders(folder);
        let list = |account: &PathBuf| list_skills_in(account, Some("anthropic-skills"));
        return accounts.iter().flat_map(list).collect();
    }
    read_skill(folder, None).into_iter().collect()
}

fn sort_by_name(mut skills: Vec<SkillInfo>) -> Vec<SkillInfo> {
    skills.sort_by_key(|skill| skill.name.to_lowercase());
    skills.dedup_by(|left, right| left.name == right.name);
    skills
}

pub fn list_own_skills(claude_dir: &Path) -> Vec<SkillInfo> {
    let has_ours = is_our_plugin(claude_dir);
    let ours = OUR_SKILLS.map(|skill| format!("{PLUGIN}:{}", skill.name));
    let folders = list_subfolders(&claude_dir.join("skills"));
    let skills = folders
        .iter()
        .flat_map(|folder| list_folder_or_plugin(folder));
    sort_by_name(
        skills
            .filter(|skill| !(has_ours && ours.contains(&skill.name)))
            .collect(),
    )
}

pub fn list_plugin_skills(claude_dir: &Path) -> Vec<SkillInfo> {
    let read_json = |path: PathBuf| -> Value {
        let bytes = fs::read(path).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    };
    let settings = read_json(claude_dir.join("settings.json"));
    let installed = read_json(claude_dir.join("plugins").join("installed_plugins.json"));
    let plugins = installed["plugins"].as_object().into_iter().flatten();
    let enabled = plugins.filter(|(id, _)| settings["enabledPlugins"][id.as_str()] == true);
    let folders = enabled.filter_map(|(_, installs)| installs[0]["installPath"].as_str());
    sort_by_name(
        folders
            .flat_map(|path| list_plugin_folder(Path::new(path)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::plugin::write_our_file;

    fn put(root: &Path, path: &str, text: &str) {
        write_our_file(&root.join(path), text).unwrap();
    }

    fn names(skills: &[SkillInfo]) -> Vec<&str> {
        skills.iter().map(|skill| skill.name.as_str()).collect()
    }

    #[test]
    fn descriptions_are_read_in_every_yaml_form() {
        for (header, about) in [
            ("description: Makes a thing", "Makes a thing"),
            ("name: a\ndescription: \"Say \\\"hi\\\"\"", "Say \"hi\""),
            ("description: >-\n  One\n  two\nname: a", "One two"),
            ("description: |\n  One\n\n  two", "One  two"),
            ("description:\n  Below", "Below"),
            ("description: Red\u{1b}[31mtext", "Red [31mtext"),
        ] {
            let text = format!("---\n{header}\n---\nbody\ndescription: no");
            assert_eq!(read_about(&text).as_deref(), Some(about), "{header}");
        }
        assert_eq!(read_about("description: no header"), None);
    }

    #[test]
    fn own_skills_and_folder_plugins_are_listed_by_the_name_to_type() {
        let root = tempfile::tempdir().unwrap();
        let claude = root.path();
        put(claude, "skills/zeta/SKILL.md", "---\ndescription: Z\n---\n");
        put(claude, "skills/empty/notes.txt", "");
        put(
            claude,
            "skills/tools/.claude-plugin/plugin.json",
            "{\"name\": \"kit\"}",
        );
        put(claude, "skills/tools/skills/fix/SKILL.md", "no header");
        put(claude, "skills/synced/acc/docs/SKILL.md", "---\n---\n");
        let exe = Path::new("x");
        (crate::skills::OUR_SKILLS[1].install)(claude, exe).unwrap();
        let skills = list_own_skills(claude);
        assert_eq!(names(&skills), ["anthropic-skills:docs", "kit:fix", "zeta"]);
        assert_eq!(skills[2].about, "Z");
        put(claude, "skills/ccl/skills/mine/SKILL.md", "");
        assert!(names(&list_own_skills(claude)).contains(&"ccl:mine"));
    }

    #[test]
    fn only_plugins_that_are_on_show_their_skills() {
        let root = tempfile::tempdir().unwrap();
        let claude = root.path().join(".claude");
        let mut installed = serde_json::Map::new();
        for (name, manifest) in [
            ("on", "{\"name\": \"on\", \"skills\": [\"./more/\"]}"),
            ("off", "{\"name\": \"off\"}"),
        ] {
            let folder = root.path().join(name);
            put(&folder, ".claude-plugin/plugin.json", manifest);
            put(&folder, "skills/one/SKILL.md", "");
            put(&folder, "more/two/SKILL.md", "");
            let install = serde_json::json!([{ "installPath": folder }]);
            installed.insert(format!("{name}@shop"), install);
        }
        let list = serde_json::json!({ "plugins": installed }).to_string();
        put(&claude, "plugins/installed_plugins.json", &list);
        assert!(list_plugin_skills(&claude).is_empty());
        let settings = "{\"enabledPlugins\": {\"on@shop\": true, \"off@shop\": false}}";
        put(&claude, "settings.json", settings);
        assert_eq!(names(&list_plugin_skills(&claude)), ["on:one", "on:two"]);
    }
}
