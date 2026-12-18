use std::fs;
use std::path::{Component, Path};

use toml::Table;

use super::{BUILTIN_SKIN_NAME, Skin, SkinIssue, builtin_skin, parse_skin};

fn make_issue(path: &str, message: String) -> SkinIssue {
    SkinIssue {
        path: path.to_string(),
        message,
    }
}

fn is_unsafe_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let is_single_name = matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    );
    !is_single_name || name.contains(['/', '\\', ':']) || name.contains("..")
}

fn load_skin_file(folder: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let file = folder.join("skin.toml");
    let text = fs::read_to_string(&file)
        .map_err(|error| make_issue("skin.toml", format!("the file cannot be read: {error}")))?;
    if let Err(error) = text.parse::<Table>() {
        let message = format!("the file is not valid TOML: {}", error.message());
        return Err(make_issue("skin.toml", message));
    }
    Ok(parse_skin(&text, Some(folder.to_path_buf())))
}

pub fn try_load_skin(name: &str, launcher_dir: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    if is_unsafe_name(name) {
        return Err(make_issue(
            "skin",
            format!("`{name}` is not a valid skin name"),
        ));
    }
    let folder = launcher_dir.join("skins").join(name);
    if folder.join("skin.toml").exists() {
        return load_skin_file(&folder);
    }
    if name == BUILTIN_SKIN_NAME {
        return Ok((builtin_skin(), Vec::new()));
    }
    Err(make_issue(
        "skin",
        format!("no skin named `{name}` was found"),
    ))
}

pub fn load_skin(name: &str, launcher_dir: &Path) -> (Skin, Vec<SkinIssue>) {
    try_load_skin(name, launcher_dir).unwrap_or_else(|issue| (builtin_skin(), vec![issue]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_skin(launcher: &Path, name: &str, text: &str) {
        let folder = launcher.join("skins").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("skin.toml"), text).unwrap();
    }

    #[test]
    fn broken_user_skin_falls_back_to_builtin() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "broken", "name = [");
        let (skin, issues) = load_skin("broken", launcher.path());
        assert_eq!(skin, builtin_skin());
        assert_eq!(issues.len(), 1);
        assert!(issues[0].message.contains("not valid TOML"));
    }

    #[test]
    fn user_skin_loads_with_its_folder() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "mine", "name = \"Mine\"");
        let (skin, issues) = load_skin("mine", launcher.path());
        assert_eq!(skin.name, "Mine");
        assert_eq!(skin.dir, Some(launcher.path().join("skins").join("mine")));
        assert!(issues.is_empty());
    }

    #[test]
    fn builtin_name_needs_no_folder() {
        let launcher = tempfile::tempdir().unwrap();
        let (skin, issues) = load_skin("synthwave", launcher.path());
        assert_eq!(skin, builtin_skin());
        assert!(issues.is_empty());
    }

    #[test]
    fn unknown_name_falls_back_with_issue() {
        let launcher = tempfile::tempdir().unwrap();
        let (skin, issues) = load_skin("nope", launcher.path());
        assert_eq!(skin, builtin_skin());
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn rejects_names_that_leave_the_skins_folder() {
        let launcher = tempfile::tempdir().unwrap();
        write_skin(launcher.path(), "ok", "name = \"Ok\"");
        for name in ["..", "../ok", "a/b", "a\\b", "", "x..y", "C:x", "C:", ":x"] {
            let (skin, issues) = load_skin(name, launcher.path());
            assert_eq!(skin, builtin_skin(), "{name}");
            assert_eq!(issues.len(), 1, "{name}");
        }
    }
}
