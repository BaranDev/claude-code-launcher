use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::skin::write_package_text;

pub const PLUGIN: &str = "ccl";
const REPOSITORY: &str = "https://github.com/BaranDev/claude-code-launcher";

pub fn find_plugin_dir(claude_dir: &Path) -> PathBuf {
    claude_dir.join("skills").join(PLUGIN)
}

pub fn find_our_skill_dir(claude_dir: &Path, name: &str) -> PathBuf {
    find_plugin_dir(claude_dir).join("skills").join(name)
}

pub fn find_manifest(plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(".claude-plugin").join("plugin.json")
}

pub fn read_manifest(plugin_dir: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(find_manifest(plugin_dir)).ok()?).ok()
}

pub fn is_our_plugin(claude_dir: &Path) -> bool {
    read_manifest(&find_plugin_dir(claude_dir))
        .is_some_and(|manifest| manifest["repository"] == REPOSITORY)
}

pub fn write_our_file(path: &Path, text: &str) -> Result<(), String> {
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder)
        .map_err(|error| format!("could not create {}, {error}", folder.display()))?;
    write_package_text(path, text)
}

fn has_nothing_else(folder: &Path) -> bool {
    fs::read_dir(folder).map_or(true, |entries| {
        let mut entries = entries.flatten();
        entries.all(|entry| entry.file_name() == ".claude-plugin")
    })
}

pub fn prepare_plugin(claude_dir: &Path) -> Result<(), String> {
    let folder = find_plugin_dir(claude_dir);
    let is_free = has_nothing_else(&folder) && !find_manifest(&folder).exists();
    if !is_our_plugin(claude_dir) && !is_free {
        return Err(format!("{} is not ours, so it stays", folder.display()));
    }
    let about = json!({
        "name": PLUGIN,
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Skills that come with claude-launcher",
        "author": { "name": "BaranDev" },
        "repository": REPOSITORY,
    });
    write_our_file(&find_manifest(&folder), &format!("{about:#}\n"))
}

pub fn drop_empty_plugin(claude_dir: &Path) {
    if !is_our_plugin(claude_dir) {
        return;
    }
    let folder = find_plugin_dir(claude_dir);
    let _ = fs::remove_dir(folder.join("skills"));
    if !has_nothing_else(&folder) {
        return;
    }
    let manifest = find_manifest(&folder);
    let _ = fs::remove_file(&manifest);
    let _ = fs::remove_dir(manifest.parent().unwrap_or(&folder));
    let _ = fs::remove_dir(&folder);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{OUR_SKILLS, OurSkillState};

    #[test]
    fn our_skills_live_in_one_plugin_that_goes_with_the_last_of_them() {
        let claude = tempfile::tempdir().unwrap();
        let exe = Path::new("/opt/claude-launcher");
        for skill in &OUR_SKILLS {
            (skill.install)(claude.path(), exe).unwrap();
            let file = find_our_skill_dir(claude.path(), skill.name).join("SKILL.md");
            let text = fs::read_to_string(file).unwrap();
            assert!(text.starts_with(&format!("---\nname: {}\n", skill.name)));
        }
        let folder = find_plugin_dir(claude.path());
        assert_eq!(read_manifest(&folder).unwrap()["name"], "ccl");
        (OUR_SKILLS[0].remove)(claude.path()).unwrap();
        assert!(is_our_plugin(claude.path()));
        (OUR_SKILLS[1].remove)(claude.path()).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn a_plugin_of_someone_else_with_our_name_is_left_alone() {
        let claude = tempfile::tempdir().unwrap();
        let manifest = find_manifest(&find_plugin_dir(claude.path()));
        write_our_file(&manifest, "{\"name\": \"ccl\"}").unwrap();
        for skill in &OUR_SKILLS {
            let refused = (skill.install)(claude.path(), Path::new("x"));
            assert!(refused.unwrap_err().contains("is not ours"));
            (skill.remove)(claude.path()).unwrap();
        }
        assert_eq!(
            fs::read_to_string(&manifest).unwrap(),
            "{\"name\": \"ccl\"}"
        );
    }

    #[test]
    fn a_stray_file_or_a_half_made_plugin_never_blocks_our_skills() {
        let claude = tempfile::tempdir().unwrap();
        let folder = find_plugin_dir(claude.path());
        let skill = &OUR_SKILLS[1];
        fs::create_dir_all(folder.join(".claude-plugin")).unwrap();
        for _ in 0..2 {
            (skill.install)(claude.path(), Path::new("x")).unwrap();
            fs::write(folder.join(".DS_Store"), "").unwrap();
            (skill.remove)(claude.path()).unwrap();
            assert!(is_our_plugin(claude.path()));
        }
    }

    #[test]
    fn a_skill_of_the_user_called_ccl_is_left_alone() {
        let claude = tempfile::tempdir().unwrap();
        let folder = find_plugin_dir(claude.path());
        write_our_file(&folder.join("SKILL.md"), "mine").unwrap();
        fs::create_dir(folder.join("skills")).unwrap();
        for skill in &OUR_SKILLS {
            let refused = (skill.install)(claude.path(), Path::new("x"));
            assert!(refused.unwrap_err().contains("is not ours"));
            assert_eq!((skill.find_state)(claude.path()), OurSkillState::NotAdded);
            (skill.remove)(claude.path()).unwrap();
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    }
}
