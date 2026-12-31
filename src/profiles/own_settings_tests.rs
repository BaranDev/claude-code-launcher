use super::*;
use crate::chats::retention::LONG_KEEP_DAYS;

struct Home {
    folder: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        let home = Home {
            folder: tempfile::tempdir().unwrap(),
        };
        let settings = Settings {
            skin: "voyage".to_string(),
            welcome_done: true,
            keep_prompt_done: true,
            added_title_env: true,
            ..Settings::default()
        };
        save_settings(&settings, &home.main()).unwrap();
        home
    }

    fn main(&self) -> PathBuf {
        self.folder.path().join(".claude")
    }

    fn work(&self) -> PathBuf {
        self.folder.path().join(".claude-work")
    }

    fn profiles(&self) -> Profiles {
        Profiles {
            others: vec![Profile {
                name: "Work".to_string(),
                dir: self.work(),
            }],
            ..Profiles::default()
        }
    }
}

#[test]
fn the_same_settings_bring_the_skins_and_how_long_chats_are_kept() {
    let home = Home::new();
    let skins = home.main().join("launcher/skins");
    fs::create_dir_all(&skins).unwrap();
    fs::write(skins.join("mine.cclskin"), "x").unwrap();
    fs::write(home.main().join(".credentials.json"), "secret").unwrap();
    raise_keep_days(&home.main(), LONG_KEEP_DAYS).unwrap();
    copy_settings(&home.main(), &home.work()).unwrap();
    let settings = load_settings(&home.work());
    assert_eq!(settings.skin, "voyage");
    assert!(settings.account_settled);
    assert!(!settings.added_title_env);
    assert!(home.work().join("launcher/skins/mine.cclskin").is_file());
    assert!(!home.work().join(".credentials.json").exists());
    assert_eq!(read_keep_limit(&home.work()).days, LONG_KEEP_DAYS);
}

#[test]
fn the_same_settings_never_make_claude_delete_chats_sooner() {
    let home = Home::new();
    raise_keep_days(&home.main(), 7).unwrap();
    copy_settings(&home.main(), &home.work()).unwrap();
    assert!(loses_old_chats(&home.work()));
    raise_keep_days(&home.main(), 90).unwrap();
    raise_keep_days(&home.work(), LONG_KEEP_DAYS).unwrap();
    copy_settings(&home.main(), &home.work()).unwrap();
    assert_eq!(read_keep_limit(&home.work()).days, LONG_KEEP_DAYS);
}

#[test]
fn own_settings_start_with_the_standard_ones_and_keep_what_is_there() {
    let home = Home::new();
    raise_keep_days(&home.main(), LONG_KEEP_DAYS).unwrap();
    start_own_settings(&home.main(), &home.work()).unwrap();
    let settings = load_settings(&home.work());
    assert_eq!(settings.skin, Settings::default().skin);
    assert!(settings.welcome_done && settings.account_settled);
    assert!(loses_old_chats(&home.work()));
    let chosen = Settings {
        skin: "medieval".to_string(),
        account_settled: false,
        ..settings
    };
    save_settings(&chosen, &home.work()).unwrap();
    start_own_settings(&home.main(), &home.work()).unwrap();
    assert_eq!(load_settings(&home.work()).skin, "medieval");
    assert!(is_settled(&home.work()));
}

#[test]
fn accounts_from_older_versions_are_asked_about_once_and_only_when_main_keeps_chats() {
    let home = Home::new();
    let count = || list_accounts_to_protect(&home.profiles(), &home.main()).len();
    let copied = load_settings(&home.main());
    save_settings(&copied, &home.work()).unwrap();
    assert_eq!(count(), 0);
    raise_keep_days(&home.main(), LONG_KEEP_DAYS).unwrap();
    assert_eq!(count(), 1);
    mark_settled(&home.work()).unwrap();
    assert_eq!(count(), 0);
    save_settings(&copied, &home.work()).unwrap();
    raise_keep_days(&home.work(), 90).unwrap();
    assert_eq!(count(), 0);
}
