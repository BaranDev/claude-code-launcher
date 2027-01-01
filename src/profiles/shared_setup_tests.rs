use super::*;
use serde_json::json;

struct Home {
    folder: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        let home = Home {
            folder: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(home.main().join("rules")).unwrap();
        fs::create_dir_all(home.main().join("skills/hello")).unwrap();
        fs::create_dir_all(home.work().join("skills/synced")).unwrap();
        fs::write(home.main().join("rules/one.md"), "one").unwrap();
        fs::write(home.main().join("skills/hello/SKILL.md"), "hi").unwrap();
        fs::write(home.main().join("CLAUDE.md"), "@RTK.md").unwrap();
        fs::write(home.main().join("RTK.md"), "rtk").unwrap();
        fs::write(home.main().join(".credentials.json"), "secret").unwrap();
        home
    }

    fn main(&self) -> PathBuf {
        self.folder.path().join(".claude")
    }

    fn work(&self) -> PathBuf {
        self.folder.path().join(".claude-work")
    }

    fn write(&self, path: &Path, value: &Value) {
        fs::write(path, value.to_string()).unwrap();
    }

    fn read(&self, path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    fn share(&self) {
        share_setup(&self.main(), &self.work()).unwrap();
    }
}

#[test]
fn the_setup_comes_along_and_the_login_stays_out() {
    let home = Home::new();
    let main_settings = json!({
        "cleanupPeriodDays": 9,
        "statusLine": {"type": "command", "command": "bash line.sh"},
        "permissions": {"allow": ["Bash(ls)"]},
    });
    home.write(&home.main().join("settings.json"), &main_settings);
    home.write(
        &home.work().join("settings.json"),
        &json!({"cleanupPeriodDays": 99}),
    );
    home.write(
        &home.folder.path().join(".claude.json"),
        &json!({
            "oauthAccount": {"emailAddress": "main@example.com"},
            "mcpServers": {"docs": {"command": "docs"}},
            "projects": {"/shop": {"hasTrustDialogAccepted": true}, "/new": {"hasTrustDialogAccepted": false}},
        }),
    );
    home.write(
        &home.work().join(".claude.json"),
        &json!({
            "oauthAccount": {"emailAddress": "work@example.com"},
            "projects": {"/shop": {"hasTrustDialogAccepted": false, "lastCost": 1}},
        }),
    );
    home.share();
    let settings = home.read(&home.work().join("settings.json"));
    assert_eq!(settings["cleanupPeriodDays"], 99);
    assert_eq!(settings["statusLine"], main_settings["statusLine"]);
    assert_eq!(settings["permissions"], main_settings["permissions"]);
    let claude = home.read(&home.work().join(".claude.json"));
    assert_eq!(claude["oauthAccount"]["emailAddress"], "work@example.com");
    assert_eq!(claude["mcpServers"]["docs"]["command"], "docs");
    assert_eq!(claude["projects"]["/shop"]["hasTrustDialogAccepted"], true);
    assert_eq!(claude["projects"]["/shop"]["lastCost"], 1);
    assert!(claude["projects"].get("/new").is_none());
    for file in [
        "CLAUDE.md",
        "RTK.md",
        "rules/one.md",
        "skills/hello/SKILL.md",
        "skills/synced",
    ] {
        assert!(home.work().join(file).exists(), "{file}");
    }
    assert!(!home.work().join(".credentials.json").exists());
    assert_eq!(home.read(&home.main().join("settings.json")), main_settings);
}

#[test]
fn later_changes_follow_and_what_was_changed_here_stays() {
    let home = Home::new();
    let (main, work) = (
        home.main().join("settings.json"),
        home.work().join("settings.json"),
    );
    home.write(
        &main,
        &json!({"theme": "dark", "model": "a", "permissions": {"allow": ["x"]}}),
    );
    home.share();
    let mut here = home.read(&work);
    here["theme"] = json!("light");
    home.write(&work, &here);
    home.write(&main, &json!({"theme": "blue", "model": "b"}));
    fs::write(home.main().join("CLAUDE.md"), "new").unwrap();
    fs::write(home.work().join("RTK.md"), "mine").unwrap();
    fs::remove_file(home.main().join("RTK.md")).unwrap();
    home.share();
    let settings = home.read(&work);
    assert_eq!(settings["theme"], "light");
    assert_eq!(settings["model"], "b");
    assert!(settings["permissions"].get("allow").is_none());
    let read = |name: &str| fs::read_to_string(home.work().join(name)).unwrap();
    assert_eq!(read("CLAUDE.md"), "new");
    assert_eq!(read("RTK.md"), "mine");
}

#[test]
fn what_was_removed_here_does_not_come_back_and_damaged_files_stay() {
    let home = Home::new();
    let (main, work) = (
        home.main().join("settings.json"),
        home.work().join("settings.json"),
    );
    home.write(&main, &json!({"hooks": {"Stop": []}, "theme": "dark"}));
    home.share();
    home.write(&work, &json!({"theme": "dark"}));
    home.share();
    assert_eq!(home.read(&work), json!({"theme": "dark"}));
    fs::write(&work, "{ broken").unwrap();
    assert!(share_setup(&home.main(), &home.work()).is_err());
    assert_eq!(fs::read_to_string(&work).unwrap(), "{ broken");
}

#[test]
fn removing_the_account_folder_never_touches_the_main_one() {
    let home = Home::new();
    home.share();
    fs::remove_dir_all(home.work()).unwrap();
    assert!(home.main().join("skills/hello/SKILL.md").is_file());
    assert!(home.main().join("rules/one.md").is_file());
}
