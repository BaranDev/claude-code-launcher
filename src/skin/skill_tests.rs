use std::ffi::OsString;
use std::fs;
use std::path::Path;

use super::drawing::read_drawing;
use super::parse_skin;
use super::skill::{
    SKILL_VERSION, SkillInstall, SkillState, build_skin_chat_args, find_skill_dir,
    has_skill_update, install_skill, read_skill_state, remove_skill, render_skill,
};
use crate::setup::uninstall::Targets;

const OTHER_SKILL: &str = "---\nname: create-ccl-skin\ndescription: mine\n---\nmy own skill\n";

fn write_skill_md(claude: &Path, text: &str) {
    let folder = find_skill_dir(claude);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), text).unwrap();
}

fn read_skill_md(claude: &Path) -> String {
    fs::read_to_string(find_skill_dir(claude).join("SKILL.md")).unwrap()
}

fn make_targets(root: &Path) -> Targets {
    let claude_dir = root.join(".claude");
    Targets {
        is_windows: false,
        launcher_dir: claude_dir.join("launcher"),
        claude_dir,
        install_dir: root.join("bin"),
        local_app_data: root.join("local"),
        should_remove_title_env: false,
        has_path_entry: false,
        npm_bin_dir: None,
        other_folders: Vec::new(),
    }
}

#[test]
fn installs_when_missing_and_updates_when_older() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let exe = Path::new("/opt/tools/claude-launcher");
    assert_eq!(read_skill_state(&claude), SkillState::Missing);
    let (folder, outcome) = install_skill(&claude, exe).unwrap();
    assert_eq!(outcome, SkillInstall::Installed);
    assert_eq!(folder, find_skill_dir(&claude));
    assert!(folder.join("reference.md").is_file());
    let version = env!("CARGO_PKG_VERSION").to_string();
    assert_eq!(read_skill_state(&claude), SkillState::Ours(version));
    let older = read_skill_md(&claude)
        .replace(env!("CARGO_PKG_VERSION"), "0.0.1")
        .replace(&format!("metadata:\n  version: \"{SKILL_VERSION}\"\n"), "");
    write_skill_md(&claude, &older);
    fs::write(folder.join("reference.md"), "stale").unwrap();
    assert_eq!(
        read_skill_state(&claude),
        SkillState::Ours("0.0.1".to_string())
    );
    assert_eq!(
        install_skill(&claude, exe).unwrap().1,
        SkillInstall::Updated
    );
    assert_eq!(read_skill_md(&claude), render_skill(exe));
    assert_ne!(
        fs::read_to_string(folder.join("reference.md")).unwrap(),
        "stale"
    );
}

#[test]
fn an_up_to_date_skill_is_left_untouched() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let exe = Path::new("/opt/tools/claude-launcher");
    let (folder, _) = install_skill(&claude, exe).unwrap();
    let skill = folder.join("SKILL.md");
    let written = fs::metadata(&skill).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(
        install_skill(&claude, exe).unwrap().1,
        SkillInstall::Current
    );
    assert_eq!(fs::metadata(&skill).unwrap().modified().unwrap(), written);
}

#[test]
fn a_skill_at_the_latest_version_is_never_rewritten() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let (folder, _) = install_skill(&claude, Path::new("/old/place/claude-launcher")).unwrap();
    fs::write(folder.join("reference.md"), "edited").unwrap();
    let exe = Path::new("/new/place/claude-launcher");
    assert_eq!(
        install_skill(&claude, exe).unwrap().1,
        SkillInstall::Current
    );
    assert_eq!(
        read_skill_md(&claude),
        render_skill(Path::new("/old/place/claude-launcher"))
    );
    assert_eq!(
        fs::read_to_string(folder.join("reference.md")).unwrap(),
        "edited"
    );
}

#[test]
fn a_skill_with_another_version_or_none_is_rewritten() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let exe = Path::new("/opt/tools/claude-launcher");
    let latest = format!("version: \"{SKILL_VERSION}\"");
    crate::skills::plugin::prepare_plugin(&claude).unwrap();
    for other in ["version: \"1\"", "version: \"99\"", ""] {
        let older = render_skill(exe).replace(&latest, other);
        write_skill_md(&claude, &older);
        assert_eq!(
            install_skill(&claude, exe).unwrap().1,
            SkillInstall::Updated,
            "{other:?}"
        );
        assert_eq!(read_skill_md(&claude), render_skill(exe));
    }
}

#[test]
fn the_frontmatter_carries_the_skill_version() {
    let text = render_skill(Path::new("claude-launcher"));
    let frontmatter = text.split("\n---\n").next().unwrap();
    let expected = format!("metadata:\n  version: \"{SKILL_VERSION}\"");
    assert!(frontmatter.contains(&expected), "{frontmatter}");
    assert!(!text.contains("{skill_version}"));
}

#[test]
fn the_marker_sits_right_after_the_frontmatter() {
    let text = render_skill(Path::new("claude-launcher"));
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("---"));
    let after_frontmatter: Vec<&str> = lines.skip_while(|line| *line != "---").skip(1).collect();
    assert_eq!(
        after_frontmatter[0],
        format!(
            "<!-- ccl-skin skill written by claude-launcher {} -->",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn user_owned_skill_is_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let targets = make_targets(root.path());
    write_skill_md(&targets.claude_dir, OTHER_SKILL);
    assert_eq!(read_skill_state(&targets.claude_dir), SkillState::Theirs);
    let (folder, _) = install_skill(&targets.claude_dir, Path::new("claude-launcher")).unwrap();
    assert_eq!(folder, find_skill_dir(&targets.claude_dir));
    assert_eq!(read_skill_md(&targets.claude_dir), OTHER_SKILL);
    assert!(!folder.join("reference.md").exists());
    assert_eq!(remove_skill(&targets.claude_dir), Ok(false));
    assert_eq!(read_skill_md(&targets.claude_dir), OTHER_SKILL);
    assert!(
        targets
            .list_leftovers()
            .iter()
            .all(|line| !line.contains("skill"))
    );
    let note = targets.describe_user_skill().unwrap();
    assert!(note.ends_with("is not ours, so it stays."), "{note}");
    assert!(targets.reset_launcher(false).is_empty());
    assert_eq!(read_skill_md(&targets.claude_dir), OTHER_SKILL);
    targets.remove_leftovers(&|_| Ok(()));
    assert_eq!(read_skill_md(&targets.claude_dir), OTHER_SKILL);
}

#[test]
fn our_skill_is_listed_and_removed_by_reset_and_uninstall() {
    let root = tempfile::tempdir().unwrap();
    let targets = make_targets(root.path());
    install_skill(&targets.claude_dir, Path::new("claude-launcher")).unwrap();
    let listed = targets.list_leftovers();
    let folder = find_skill_dir(&targets.claude_dir);
    assert!(
        listed
            .iter()
            .any(|line| line.starts_with("skill in ")
                && line.contains(&folder.display().to_string())),
        "{listed:?}"
    );
    assert!(targets.reset_launcher(false).is_empty());
    assert!(!folder.exists());
    install_skill(&targets.claude_dir, Path::new("claude-launcher")).unwrap();
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert!(!folder.exists());
}

#[test]
fn removing_our_skill_keeps_other_files_in_its_folder() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let (folder, _) = install_skill(&claude, Path::new("claude-launcher")).unwrap();
    fs::write(folder.join("notes.txt"), "keep").unwrap();
    assert_eq!(remove_skill(&claude), Ok(true));
    assert!(!folder.join("SKILL.md").exists());
    assert!(folder.join("notes.txt").is_file());
}

#[test]
fn skill_names_the_launcher_path_and_all_questions() {
    let exe = Path::new("/opt/my tools/claude-launcher");
    let text = render_skill(exe);
    assert!(text.contains("'/opt/my tools/claude-launcher' skin check"));
    assert!(text.contains("'/opt/my tools/claude-launcher' skin pack"));
    assert!(text.contains("'/opt/my tools/claude-launcher' skin use"));
    assert!(!text.contains("{launcher"));
    assert!(!text.contains("{version}"));
    for topic in [
        "Vibe",
        "Dark or light",
        "use as a background",
        "Title text",
        "Greeting tone",
        "Marks to show",
        "behind Claude's text",
        "Skin name and author",
    ] {
        assert!(text.contains(topic), "{topic}");
    }
    for part in [
        "reference.md",
        "2048",
        "8 MB",
        "64 frames",
        "32 layers",
        "48 MB",
    ] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn skill_prose_follows_the_house_rules() {
    let text = render_skill(Path::new("claude-launcher"));
    assert!(!text.contains('\u{2014}'));
    let body = text.splitn(3, "---\n").nth(2).unwrap();
    let mut is_code = false;
    for line in body.lines() {
        is_code ^= line.starts_with("```");
        if is_code {
            continue;
        }
        let prose = line.split('`').step_by(2).collect::<String>();
        assert!(!prose.contains(';') && !prose.contains(':'), "{line}");
    }
}

#[test]
fn chat_args_name_the_session_and_call_the_skill() {
    assert_eq!(
        build_skin_chat_args(Path::new("/none")),
        vec![
            OsString::from("-n"),
            OsString::from("CCL Skin Creation"),
            OsString::from("/ccl:create-ccl-skin")
        ]
    );
}

#[test]
fn commands_are_quoted_for_sh_and_powershell() {
    let dollar = render_skill(Path::new("/opt/my $tools/it's/claude-launcher"));
    assert!(dollar.contains("'/opt/my $tools/it'\\''s/claude-launcher' skin check <folder>"));
    assert!(dollar.contains("& '/opt/my $tools/it''s/claude-launcher' skin check <folder>"));
    let spaced = render_skill(Path::new(
        "C:\\Program Files\\claude launcher\\claude-launcher.exe",
    ));
    assert!(spaced.contains(
        "& 'C:\\Program Files\\claude launcher\\claude-launcher.exe' skin check <folder>"
    ));
    assert!(!spaced.contains("\"C:\\Program Files"));
}

#[test]
fn skill_gives_a_worked_example_and_fallbacks() {
    let text = render_skill(Path::new("claude-launcher"));
    for part in [
        "title = \"NIGHT\\nHARBOR\"",
        "type = \"image\"",
        "frames = 4",
        "exits with code 0",
        "If you already have a picture, give me its path.",
        "<name>.cclskin",
        "you decide",
        "in the same folder as this SKILL.md",
        "never suggest a particular language",
    ] {
        assert!(text.contains(part), "{part}");
    }
}

#[test]
fn the_worked_example_passes_skin_check() {
    let text = render_skill(Path::new("claude-launcher"));
    let start = text.find("```toml\n").unwrap() + 8;
    let end = start + text[start..].find("```").unwrap();
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("night-harbor");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), &text[start..end]).unwrap();
    fs::write(
        folder.join("boat.png"),
        crate::skin::test_png::encode_blank(64, 16),
    )
    .unwrap();
    let mut out = Vec::new();
    let code = crate::skin::check_skin(&folder.display().to_string(), root.path(), &mut out);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
}

#[test]
fn skill_tells_how_to_replace_an_existing_package() {
    let text = render_skill(Path::new("/opt/claude-launcher"));
    assert!(text.contains("`--force`"));
}

#[test]
fn the_skill_asks_before_it_draws_and_needs_no_other_program() {
    let text = render_skill(Path::new("claude-launcher"));
    for banned in ["python", "Python", "write_png", "zlib", "```python"] {
        assert!(!text.contains(banned), "{banned}");
    }
    assert!(text.contains("Never use or suggest image generators"));
    assert!(text.matches("Do you want me to draw it?").count() >= 4);
    assert!(text.contains("skin draw"));
    let drawing = text.split("```text\n").nth(1).unwrap();
    let drawing = drawing.split("```").next().unwrap();
    assert_eq!(read_drawing(drawing).unwrap().frames.len(), 2);
    let section = "[notifications]";
    let popups = &text[text.find(&format!("```toml\n{section}")).unwrap() + 8..];
    let (_, issues) = parse_skin(popups.split("```").next().unwrap(), None);
    assert!(issues.is_empty(), "{issues:?}");
    assert!(text.contains("layers that need no files"));
}

#[test]
fn the_skill_of_older_versions_makes_way_for_the_plugin() {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    let old = claude.join("skills").join("ccl-skin");
    let exe = Path::new("claude-launcher");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("SKILL.md"), render_skill(exe)).unwrap();
    fs::write(old.join("reference.md"), "").unwrap();
    assert!(has_skill_update(&claude));
    assert_eq!(build_skin_chat_args(&claude)[2], "/ccl-skin");
    let (_, outcome) = install_skill(&claude, exe).unwrap();
    assert_eq!(outcome, SkillInstall::Updated);
    assert!(!old.exists() && !has_skill_update(&claude));
    assert_eq!(build_skin_chat_args(&claude)[2], "/ccl:create-ccl-skin");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("SKILL.md"), OTHER_SKILL).unwrap();
    remove_skill(&claude).unwrap();
    assert!(old.join("SKILL.md").is_file());
    assert!(!claude.join("skills").join("ccl").exists());
}
