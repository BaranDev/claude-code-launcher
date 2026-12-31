use std::fs;
use std::path::{Component, Path};

use toml::Table;

use super::{
    Skin, SkinIssue, builtin_skin, load_builtin_skin, load_notification_picture, load_skin_package,
    parse_skin, resolve_skin_path,
};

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

pub(super) fn load_skin_file(folder: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let file = resolve_skin_path(folder, "skin.toml")
        .map_err(|message| make_issue("skin.toml", message))?;
    let text = fs::read_to_string(&file)
        .map_err(|error| make_issue("skin.toml", format!("the file cannot be read: {error}")))?;
    if let Err(error) = text.parse::<Table>() {
        let message = format!("the file is not valid TOML: {}", error.message());
        return Err(make_issue("skin.toml", message));
    }
    let (mut skin, mut issues) = parse_skin(&text, Some(folder.to_path_buf()));
    load_notification_picture(&mut skin, &mut issues);
    Ok((skin, issues))
}

pub fn try_load_skin(name: &str, launcher_dir: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    if is_unsafe_name(name) {
        return Err(make_issue(
            "skin",
            format!("`{name}` is not a valid skin name"),
        ));
    }
    let package = launcher_dir.join("skins").join(format!("{name}.cclskin"));
    if package.is_file() {
        return load_skin_package(&package);
    }
    let folder = launcher_dir.join("skins").join(name);
    if folder.join("skin.toml").exists() {
        return load_skin_file(&folder);
    }
    load_builtin_skin(name).unwrap_or_else(|| {
        Err(make_issue(
            "skin",
            format!("no skin named `{name}` was found"),
        ))
    })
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
        assert_eq!(skin.name, builtin_skin().name);
        assert!(skin.images.contains_key("terminal-bg.png"));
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

    #[cfg(unix)]
    #[test]
    fn manifest_symlinked_outside_the_skin_folder_is_refused() {
        let launcher = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("elsewhere.toml"), "name = \"Outside\"").unwrap();
        let folder = launcher.path().join("skins").join("sneaky");
        std::fs::create_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("elsewhere.toml"),
            folder.join("skin.toml"),
        )
        .unwrap();
        let refused = try_load_skin("sneaky", launcher.path()).unwrap_err();
        assert!(
            refused.message.contains("outside the skin folder"),
            "{}",
            refused.message
        );
        let (skin, issues) = load_skin("sneaky", launcher.path());
        assert_eq!(skin, builtin_skin());
        assert_eq!(issues.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn manifest_symlinked_inside_the_skin_folder_still_loads() {
        let launcher = tempfile::tempdir().unwrap();
        let folder = launcher.path().join("skins").join("linked");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("real.toml"), "name = \"Linked\"").unwrap();
        std::os::unix::fs::symlink(folder.join("real.toml"), folder.join("skin.toml")).unwrap();
        let (skin, issues) = load_skin("linked", launcher.path());
        assert_eq!(skin.name, "Linked");
        assert!(issues.is_empty());
    }
}
