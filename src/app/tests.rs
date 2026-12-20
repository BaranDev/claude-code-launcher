use super::*;

fn chat(id: &str, title: &str) -> Chat {
    Chat {
        id: id.to_string(),
        dir: "/x".to_string(),
        leaf: "x".to_string(),
        ts_ms: 0,
        title: title.to_string(),
        branch: None,
        model: None,
        size: 0,
        count: 0,
        prompts: Vec::new(),
        prompts_lower: Vec::new(),
        transcript: std::path::PathBuf::new(),
    }
}

#[test]
fn outro_describes_resume_with_the_chat_title() {
    let outcome = Outcome::Resume {
        dir: "/x".into(),
        id: "b".into(),
    };
    let chats = [chat("a", "first"), chat("b", "second")];
    assert_eq!(
        describe_outro(&outcome, &chats),
        Some(("resuming", "second".to_string()))
    );
}

#[test]
fn tab_name_is_the_chat_name_or_the_folder_leaf() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("b.jsonl");
    std::fs::write(
        &path,
        "{\"type\":\"custom-title\",\"customTitle\":\"second\\nline\"}\n",
    )
    .unwrap();
    let mut renamed = chat("b", "second");
    renamed.transcript = path;
    let resume = Outcome::Resume {
        dir: "/x".into(),
        id: "b".into(),
    };
    assert_eq!(
        find_tab_name(&resume, &[renamed]),
        Some("second".to_string())
    );
    let new_chat = Outcome::NewChat {
        dir: "/work/demo".into(),
    };
    assert_eq!(find_tab_name(&new_chat, &[]), Some("demo".to_string()));
    assert_eq!(find_tab_name(&Outcome::Leave, &[]), None);
}

#[test]
fn untitled_resume_names_the_tab_like_the_first_hook_event() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("b.jsonl");
    let first =
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"first prompt\"}}\n";
    let newest =
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"newest prompt\"}}\n";
    std::fs::write(&path, format!("{first}{newest}")).unwrap();
    let mut untitled = chat("b", "newest prompt");
    untitled.transcript = path.clone();
    let resume = Outcome::Resume {
        dir: "/x".into(),
        id: "b".into(),
    };
    let launcher_name = find_tab_name(&resume, &[untitled]);
    let hook_name = find_chat_name(Some(&path), None, Some("/x"));
    assert_eq!(launcher_name, Some(hook_name));
    assert_eq!(launcher_name, Some("first prompt".to_string()));
}

fn announce(
    launcher: &Path,
    claude: &Path,
    tab_status: TabStatus,
    written: &mut Vec<u8>,
) -> Option<String> {
    let mut settings = Settings {
        tab_status,
        ..Settings::default()
    };
    let exe = Path::new("/opt/claude-launcher");
    announce_tab_start(
        &mut settings,
        (launcher, claude),
        Some(exe),
        Some("demo".into()),
        |bytes| *written = bytes.to_vec(),
    )
}

#[test]
fn claude_config_dir_wins_over_the_home_folder() {
    let home = Some(PathBuf::from("/h"));
    assert_eq!(
        choose_claude_dir(Some("/c".to_string()), home.clone()),
        Some(PathBuf::from("/c"))
    );
    assert_eq!(
        choose_claude_dir(None, home),
        Some(PathBuf::from("/h").join(".claude"))
    );
    assert_eq!(choose_claude_dir(None, None), None);
}

#[test]
fn tab_start_is_written_only_when_the_hooks_are_in_place() {
    let launcher = tempfile::tempdir().unwrap();
    let claude = tempfile::tempdir().unwrap();
    let mut written = Vec::new();
    let warning = announce(
        launcher.path(),
        claude.path(),
        TabStatus::Launcher,
        &mut written,
    );
    assert_eq!(warning, None);
    assert_eq!(written, b"\x1b]9;4;0;0\x07\x1b]2;demo\x07");

    let mut everywhere_write = Vec::new();
    announce(
        launcher.path(),
        claude.path(),
        TabStatus::Everywhere,
        &mut everywhere_write,
    );
    assert_eq!(everywhere_write, written);

    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let mut failed_write = Vec::new();
    let warning = announce(
        &blocked,
        claude.path(),
        TabStatus::Launcher,
        &mut failed_write,
    );
    assert!(warning.is_some());
    assert!(failed_write.is_empty());

    let mut disabled_write = Vec::new();
    announce(
        launcher.path(),
        claude.path(),
        TabStatus::Off,
        &mut disabled_write,
    );
    assert!(disabled_write.is_empty());
}

#[test]
fn intro_off_in_skin_skips_intro() {
    let quiet = crate::skin::parse_skin("[intro]\nenabled = false\n", None).0;
    let loud = crate::skin::builtin_skin();
    assert!(should_play_intro_for(true, &loud, true));
    assert!(!should_play_intro_for(true, &quiet, true));
    assert!(!should_play_intro_for(true, &loud, false));
    assert!(!should_play_intro_for(false, &loud, true));
}

#[test]
fn outro_describes_new_chat_and_skips_leave() {
    let new_chat = Outcome::NewChat { dir: "/tmp".into() };
    assert_eq!(
        describe_outro(&new_chat, &[]),
        Some(("new_chat", "/tmp".to_string()))
    );
    assert_eq!(describe_outro(&Outcome::Leave, &[]), None);
}

#[test]
fn chosen_skin_is_saved() {
    let root = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    assert_eq!(save_chosen_skin(&mut settings, "mine", root.path()), None);
    let claude = tempfile::tempdir().unwrap();
    assert_eq!(Settings::load(root.path(), claude.path()).skin, "mine");
}

#[test]
fn failed_skin_save_gives_a_warning() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let mut settings = Settings::default();
    let warning = save_chosen_skin(&mut settings, "mine", &blocked).unwrap();
    assert!(warning.starts_with("claude-launcher: could not save settings to "));
    assert_eq!(settings.skin, "mine");
}

#[test]
fn lost_chat_load_gives_an_empty_list() {
    let (_sender, receiver) = mpsc::channel();
    assert!(collect_chats(ChatLoad::Lost, &receiver).is_empty());
}

#[test]
fn pending_chat_load_waits_for_the_thread() {
    let (sender, receiver) = mpsc::channel();
    sender.send(vec![chat("a", "first")]).unwrap();
    assert_eq!(collect_chats(ChatLoad::Pending, &receiver).len(), 1);
}
