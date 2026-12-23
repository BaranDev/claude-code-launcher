use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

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
        .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    fs::write(path, text).map_err(|error| format!("could not write {}: {error}", path.display()))
}

pub fn prepare_plugin(claude_dir: &Path) -> Result<(), String> {
    let folder = find_plugin_dir(claude_dir);
    let manifest = find_manifest(&folder);
    if manifest.exists() && !is_our_plugin(claude_dir) {
        return Err(format!("{} is not ours, so it stays", folder.display()));
    }
    let about = json!({
        "name": PLUGIN,
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Skills that come with claude-launcher",
        "author": { "name": "BaranDev" },
        "repository": REPOSITORY,
    });
    write_our_file(&manifest, &format!("{about:#}\n"))
}

pub fn drop_empty_plugin(claude_dir: &Path) {
    let folder = find_plugin_dir(claude_dir);
    let _ = fs::remove_dir(folder.join("skills"));
    if folder.join("skills").exists() || !is_our_plugin(claude_dir) {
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
    use crate::skills::OUR_SKILLS;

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
}
