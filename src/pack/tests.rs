use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::folders::{encode_folder, translate_line, translate_path};
use super::*;
use crate::chats::Chat;
use crate::organize::{SavedChat, TabSet, TabSets};

const ID: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const OLD_DIR: &str = "D:\\İş\\demo";
const SECRETS: [&str; 6] = [
    "ghp_FAKEfakeFAKEfake1234567890",
    "plain-password-value",
    "sk-ant-FAKE1234567890abcdef",
    "flag-value-hidden",
    "Zx9kQ2mN7pR4tV8wY1bC5dF3gH6jL0aS",
    "url-token-hidden",
];

struct Computer {
    root: TempDir,
    source: PackSource,
}

fn new_computer() -> Computer {
    let root = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    fs::create_dir_all(&claude).unwrap();
    let source = PackSource::find(&claude, &claude.join("launcher"), root.path(), false);
    Computer { root, source }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn read_value(path: &Path) -> Value {
    serde_json::from_str(&read(path)).unwrap()
}

fn long_name() -> String {
    format!("çalışma-ğüşöı-{}.md", "a".repeat(120))
}

fn fill(computer: &Computer) -> Chat {
    let claude = &computer.source.claude_dir;
    let settings = json!({
        "theme": "dark",
        "env": { "ANTHROPIC_API_KEY": SECRETS[2], "EMPTY": "" },
        "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": format!("run --token {}", SECRETS[3]) }] }] },
    });
    put(&claude.join("settings.json"), &settings.to_string());
    put(&claude.join("CLAUDE.md"), "rules of the house");
    put(&claude.join("rules").join(long_name()), "long");
    put(&claude.join("skills/a/SKILL.md"), "skill");
    for denied in [
        ".env",
        "my.key",
        "token.txt",
        ".git/config",
        "node_modules/x.js",
    ] {
        put(&claude.join("skills/a").join(denied), SECRETS[1]);
    }
    put(&claude.join(".credentials.json"), SECRETS[1]);
    put(
        &claude.join("plugins/installed_plugins.json"),
        r#"{"plugins":{"tool@market":[]}}"#,
    );
    let folder = claude.join("projects").join(encode_folder(OLD_DIR));
    put(&folder.join("memory/MEMORY.md"), "remember");
    let cwd = json!({ "type": "user", "cwd": format!("{OLD_DIR}\\sub") });
    let transcript = folder.join(format!("{ID}.jsonl"));
    put(&transcript, &format!("{cwd}\n"));
    put(&folder.join(ID).join("tool-results/out.txt"), "output");
    let history = json!({ "display": "hi", "project": OLD_DIR, "sessionId": ID });
    let other = json!({ "display": "no", "project": OLD_DIR, "sessionId": "other" });
    put(
        &claude.join("history.jsonl"),
        &format!("{history}\n{other}\n"),
    );
    let server = json!({
        "command": "npx",
        "args": ["server", "--api-key", SECRETS[3], SECRETS[4]],
        "env": { "GITHUB_TOKEN": SECRETS[0] },
        "headers": { "Authorization": format!("Bearer {}", SECRETS[1]) },
        "url": format!("https://x.test/?token={}", SECRETS[5]),
    });
    let claude_json = json!({ "oauthAccount": SECRETS[1], "mcpServers": { "github": server } });
    put(&computer.source.claude_json, &claude_json.to_string());
    put(
        &computer.source.launcher_dir.join("skins/mine/skin.toml"),
        "x=1",
    );
    put(
        &computer.source.launcher_dir.join("groups.toml"),
        &format!("favorite_chats = [\"{ID}\"]\n"),
    );
    Chat {
        id: ID.to_string(),
        dir: OLD_DIR.to_string(),
        transcript,
        ..Chat::default()
    }
}

fn make_pack(computer: &Computer, what: PackWhat) -> PathBuf {
    let chat = fill(computer);
    let plan = plan_pack(&computer.source, &[chat], &what);
    let target = computer.root.path().join("setup.tar.gz");
    write_pack(&computer.source, &plan, &target).unwrap();
    target
}

fn folder_map(computer: &Computer) -> Vec<(String, String)> {
    let new = computer.root.path().join("work").display().to_string();
    vec![("d:/İş".to_string(), new)]
}

fn unpack(pack: &Path, computer: &Computer, take: &[&str]) -> UnpackReport {
    let map = folder_map(computer);
    let plan = plan_unpack(pack, &computer.source, &map).unwrap();
    let take: BTreeSet<String> = take.iter().map(|name| name.to_string()).collect();
    apply_unpack(pack, &computer.source, &plan, &take, &map, 5).unwrap()
}

#[test]
fn only_our_own_skills_stay_behind() {
    let computer = new_computer();
    let claude = &computer.source.claude_dir;
    let list_ccl = || {
        let plan = plan_pack(&computer.source, &[], &PackWhat::Everything);
        let names = plan.files.into_iter().map(|file| file.name);
        names
            .filter(|name| name.starts_with("claude/skills/ccl/"))
            .collect::<Vec<_>>()
    };
    for skill in &crate::skills::OUR_SKILLS {
        (skill.install)(claude, Path::new("x")).unwrap();
    }
    assert!(list_ccl().is_empty());
    put(&claude.join("skills/ccl/skills/mine/SKILL.md"), "mine");
    let mut kept = list_ccl();
    kept.sort();
    assert_eq!(
        kept,
        [
            "claude/skills/ccl/.claude-plugin/plugin.json",
            "claude/skills/ccl/skills/mine/SKILL.md",
        ]
    );
}

#[test]
fn a_full_setup_arrives_on_an_empty_computer() {
    let (old, new) = (new_computer(), new_computer());
    let pack = make_pack(&old, PackWhat::Everything);
    let rule = format!("claude/rules/{}", long_name());
    let new_dir = new.root.path().join("work").join("demo");
    let new_dir = new_dir.display().to_string();
    let memory = format!(
        "claude/projects/{}/memory/MEMORY.md",
        encode_folder(OLD_DIR)
    );
    let report = unpack(
        &pack,
        &new,
        &[
            "MCP server github",
            "settings.json, env.EMPTY",
            "claude/CLAUDE.md",
            "claude/skills/a/SKILL.md",
            &rule,
            &memory,
        ],
    );
    let claude = &new.source.claude_dir;
    assert_eq!(read(&claude.join("CLAUDE.md")), "rules of the house");
    assert_eq!(read(&claude.join("rules").join(long_name())), "long");
    assert_eq!(read(&claude.join("skills/a/SKILL.md")), "skill");
    assert!(!claude.join("skills/a/.env").exists());
    assert!(!claude.join("skills/a/.git").exists());
    assert!(!claude.join(".credentials.json").exists());
    assert!(!claude.join("plugins").exists());
    let settings = read_value(&claude.join("settings.json"));
    assert_eq!(settings["theme"], "dark");
    assert!(settings.get("hooks").is_none());
    let claude_json = read_value(&new.source.claude_json);
    assert!(claude_json.get("oauthAccount").is_none());
    assert_eq!(
        claude_json["mcpServers"]["github"]["env"]["GITHUB_TOKEN"],
        ""
    );
    let folder = claude.join("projects").join(encode_folder(&new_dir));
    assert_eq!(read(&folder.join("memory/MEMORY.md")), "remember");
    assert_eq!(
        read(&folder.join(ID).join("tool-results/out.txt")),
        "output"
    );
    let line: Value = serde_json::from_str(&read(&folder.join(format!("{ID}.jsonl")))).unwrap();
    assert_eq!(
        line["cwd"].as_str().unwrap().replace('\\', "/"),
        format!("{}/sub", new_dir.replace('\\', "/"))
    );
    let history = read(&claude.join("history.jsonl"));
    assert_eq!(history.lines().count(), 1);
    assert!(history.contains("demo"));
    assert!(
        new.source
            .launcher_dir
            .join("skins/mine/skin.toml")
            .is_file()
    );
    assert_eq!(
        report.left_out_programs,
        [
            "settings.json, env.ANTHROPIC_API_KEY",
            "settings.json, hooks"
        ]
    );
    let manifest = read_manifest(&pack).unwrap();
    assert_eq!(manifest.chat_count, 1);
    assert_eq!(manifest.plugins, ["tool@market"]);
    let checklist = build_checklist(&manifest, &report);
    assert!(
        checklist
            .iter()
            .any(|line| line.ends_with("MCP server github, GITHUB_TOKEN"))
    );
    assert!(checklist.iter().any(|line| line.ends_with("tool@market")));
    assert!(checklist.iter().any(|line| line.ends_with(&new_dir)));
}

#[test]
fn files_that_steer_claude_are_left_out_until_they_are_chosen() {
    let (old, new) = (new_computer(), new_computer());
    let pack = make_pack(&old, PackWhat::Everything);
    let report = unpack(&pack, &new, &[]);
    let claude = &new.source.claude_dir;
    assert!(!claude.join("skills").exists());
    assert!(!claude.join("CLAUDE.md").exists());
    for name in ["claude/skills/a/SKILL.md", "claude/CLAUDE.md"] {
        assert!(report.left_out_programs.contains(&name.to_string()));
    }
    assert!(claude.join("history.jsonl").is_file());
}

#[cfg(unix)]
#[test]
fn a_link_to_another_place_is_left_out_and_named() {
    let old = new_computer();
    let outside = old.root.path().join("private");
    put(&outside.join("diary.md"), "private");
    let skills = old.source.claude_dir.join("skills");
    fs::create_dir_all(&skills).unwrap();
    std::os::unix::fs::symlink(&outside, skills.join("linked")).unwrap();
    let plan = plan_pack(&old.source, &[], &PackWhat::Setup);
    assert_eq!(plan.skipped_links, ["claude/skills/linked"]);
    assert!(plan.files.iter().all(|file| !file.name.contains("diary")));
}

#[test]
fn an_unknown_setting_is_asked_about() {
    let incoming = json!({ "theme": "dark", "cleanupPeriodDays": 1, "someNewCommand": "run me" });
    let keys = super::merge::compare_settings(&incoming, &json!({}));
    let asked: Vec<&str> = keys
        .iter()
        .filter(|key| key.runs_programs)
        .map(|key| key.name.as_str())
        .collect();
    assert_eq!(
        asked,
        [
            "settings.json, cleanupPeriodDays",
            "settings.json, someNewCommand"
        ]
    );
}

#[test]
fn memory_needs_trust_in_any_letter_case() {
    assert!(super::names::needs_trust("claude/projects/x/memory/a.md"));
    assert!(super::names::needs_trust("claude/projects/x/Memory/a.md"));
    assert!(!super::names::needs_trust("claude/projects/x/abc/a.md"));
}

#[test]
fn no_secret_is_anywhere_in_the_pack() {
    let old = new_computer();
    let pack = make_pack(&old, PackWhat::Everything);
    let mut bytes = Vec::new();
    GzDecoder::new(fs::File::open(&pack).unwrap())
        .read_to_end(&mut bytes)
        .unwrap();
    let text = String::from_utf8_lossy(&bytes);
    for secret in SECRETS {
        assert!(!text.contains(secret), "{secret} is in the pack");
    }
    let blanked = read_manifest(&pack).unwrap().blanked_keys;
    for place in [
        "MCP server github, GITHUB_TOKEN",
        "MCP server github, Authorization",
        "MCP server github, args 3",
        "MCP server github, args 4",
        "MCP server github, url",
        "settings.json, env.ANTHROPIC_API_KEY",
    ] {
        assert!(blanked.contains(&place.to_string()), "{place} {blanked:?}");
    }
}

#[test]
fn a_merge_keeps_local_values_and_backs_up_what_it_replaces() {
    let (old, new) = (new_computer(), new_computer());
    let pack = make_pack(&old, PackWhat::Setup);
    let claude = new.source.claude_dir.clone();
    put(&claude.join("CLAUDE.md"), "mine");
    put(
        &claude.join("settings.json"),
        r#"{"theme":"light","other":1}"#,
    );
    let mine = json!({ "numStartups": 3, "mcpServers": { "mine": { "command": "a" } } });
    put(&new.source.claude_json, &mine.to_string());
    let report = unpack(&pack, &new, &[]);
    assert_eq!(read(&claude.join("CLAUDE.md")), "mine");
    assert_eq!(read_value(&claude.join("settings.json"))["theme"], "light");
    assert!(report.kept.contains(&"claude/CLAUDE.md".to_string()));
    assert!(report.kept.contains(&"settings.json, theme".to_string()));
    let report = unpack(
        &pack,
        &new,
        &[
            "claude/CLAUDE.md",
            "settings.json, theme",
            "MCP server github",
        ],
    );
    assert_eq!(read(&claude.join("CLAUDE.md")), "rules of the house");
    let settings = read_value(&claude.join("settings.json"));
    assert_eq!(
        (&settings["theme"], &settings["other"]),
        (&json!("dark"), &json!(1))
    );
    let claude_json = read_value(&new.source.claude_json);
    assert_eq!(claude_json["numStartups"], 3);
    assert_eq!(claude_json["mcpServers"]["mine"]["command"], "a");
    assert_eq!(claude_json["mcpServers"]["github"]["command"], "npx");
    let backup = report.backup_dir.unwrap();
    assert_eq!(read(&backup.join("claude/CLAUDE.md")), "mine");
    assert!(read(&backup.join("claude/settings.json")).contains("light"));
    assert!(read(&backup.join("home/.claude.json")).contains("numStartups"));
}

#[test]
fn a_filled_key_is_not_seen_as_a_change() {
    let old = new_computer();
    let pack = make_pack(&old, PackWhat::Setup);
    let plan = plan_unpack(&pack, &old.source, &[]).unwrap();
    let changed: Vec<&UnpackItem> = plan
        .items
        .iter()
        .filter(|item| item.change != Change::Same)
        .filter(|item| item.name != "settings.json, hooks")
        .collect();
    assert!(changed.is_empty(), "{changed:?}");
}

#[test]
fn a_longer_chat_is_never_replaced_by_a_shorter_one() {
    let (old, new) = (new_computer(), new_computer());
    let pack = make_pack(&old, PackWhat::OneChat(ID.to_string()));
    let local = new
        .source
        .claude_dir
        .join("projects/elsewhere")
        .join(format!("{ID}.jsonl"));
    let long = "{\"type\":\"user\"}\n".repeat(50);
    put(&local, &long);
    let name = format!("claude/projects/{}/{ID}.jsonl", encode_folder(OLD_DIR));
    unpack(&pack, &new, &[&name]);
    assert_eq!(read(&local), long);
    assert!(!new.source.claude_dir.join("CLAUDE.md").exists());
}

#[test]
fn saved_tabs_arrive_with_their_folders_and_never_replace_your_own() {
    let (old, new) = (new_computer(), new_computer());
    let set = |name: &str, folder: &str| TabSet {
        name: name.to_string(),
        saved_ms: 1,
        chats: vec![SavedChat {
            folder: folder.to_string(),
            chat_id: Some(ID.to_string()),
            ..SavedChat::default()
        }],
    };
    let mut theirs = TabSets::default();
    theirs.put(set("Morning", OLD_DIR));
    theirs.put(set("Shop", OLD_DIR));
    theirs.save(&old.source.launcher_dir).unwrap();
    let mut mine = TabSets::default();
    mine.put(set("Morning", "/mine"));
    mine.save(&new.source.launcher_dir).unwrap();
    let pack = make_pack(&old, PackWhat::Setup);
    assert_eq!(read_manifest(&pack).unwrap().format_version, 2);
    for _ in 0..2 {
        unpack(&pack, &new, &[]);
        let sets = TabSets::load(&new.source.launcher_dir).sets;
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0], set("Morning", "/mine"));
        let folder = sets[1].chats[0].folder.replace('\\', "/");
        assert!(folder.ends_with("work/demo"), "{folder}");
    }
}

#[test]
fn network_folders_from_a_pack_are_never_used_unless_you_point_them_somewhere() {
    let share = r"\\evil\share";
    let line = |folder: &str| json!({"display": "hi", "project": folder}).to_string();
    let hidden = r#"{"project":"\u005c\u005cevil\u005cshare"}"#.to_string();
    let history = [line(share), line("//evil/share"), hidden, line("D:\\ok")].join("\n");
    let nowhere = Path::new("no-history-here");
    let added = |map: &[(String, String)]| {
        let bytes = unpack::find_new_history(history.as_bytes(), nowhere, map).unwrap();
        String::from_utf8(bytes).unwrap()
    };
    assert_eq!(added(&[]), line("D:\\ok") + "\n");
    let map = [(share.to_string(), "D:\\mine".to_string())];
    assert_eq!(added(&map).lines().count(), 4);
    assert!(!added(&map).contains("evil"));

    let chat = |folder: &str| SavedChat {
        folder: folder.to_string(),
        ..SavedChat::default()
    };
    let mut theirs = TabSets::default();
    for (name, chats) in [
        ("Mixed", vec![chat(share), chat("D:\\ok")]),
        ("Share", vec![chat("//evil/share")]),
    ] {
        theirs.put(TabSet {
            name: name.to_string(),
            saved_ms: 1,
            chats,
        });
    }
    let text = toml::to_string(&theirs).unwrap();
    let merged = merge::merge_saved_tabs(&TabSets::default(), text.as_bytes(), &[]).unwrap();
    assert_eq!(merged.sets.len(), 1);
    assert_eq!(merged.sets[0].chats, [chat("D:\\ok")]);
}

#[test]
fn old_files_from_a_transfer_are_kept_for_thirty_days() {
    let computer = new_computer();
    let backups = computer.source.launcher_dir.join("backup");
    for name in ["unpack-1000", "unpack-1000-2", "unpack-2000", "mine"] {
        put(&backups.join(name).join("a.txt"), "old");
    }
    remove_old_backups(&computer.source.launcher_dir, 1_001 + 30 * 86_400_000);
    assert!(!backups.join("unpack-1000").exists());
    assert!(!backups.join("unpack-1000-2").exists());
    assert!(backups.join("unpack-2000").exists());
    assert!(backups.join("mine").exists());
}

#[test]
fn a_pack_without_saved_tabs_opens_in_an_older_launcher() {
    let old = new_computer();
    let pack = make_pack(&old, PackWhat::Setup);
    assert_eq!(read_manifest(&pack).unwrap().format_version, 1);
}

#[test]
fn an_existing_file_is_never_overwritten_by_a_new_pack() {
    let old = new_computer();
    let pack = make_pack(&old, PackWhat::Setup);
    let plan = plan_pack(&old.source, &[], &PackWhat::Setup);
    assert!(write_pack(&old.source, &plan, &pack).is_err());
}

fn write_hostile_pack(path: &Path, name: &str, kind_is_link: bool) {
    let mut out = GzEncoder::new(fs::File::create(path).unwrap(), Compression::default());
    let manifest = br#"{"format_version":1}"#;
    let size = manifest.len() as u64;
    tar::append_entry(&mut out, "manifest.json", size, &mut &manifest[..]).unwrap();
    tar::append_entry(&mut out, "claude/CLAUDE.md", 1, &mut &b"x"[..]).unwrap();
    let mut entry = Vec::new();
    tar::append_entry(&mut entry, name, 1, &mut &b"x"[..]).unwrap();
    if kind_is_link {
        entry[156] = b'2';
        entry[148..156].fill(b' ');
        let sum: u64 = entry[..512].iter().map(|byte| u64::from(*byte)).sum();
        entry[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    }
    out.write_all(&entry).unwrap();
    tar::finish_archive(&mut out).unwrap();
    out.finish().unwrap();
}

#[test]
fn a_hostile_pack_is_refused_and_nothing_is_written() {
    let names = [
        "../x",
        "C:\\x",
        "/etc/passwd",
        "claude/../../x",
        "claude/skills/..\\x",
        "claude/skills/CON",
        "claude/skills/nul.txt",
        "claude/.credentials.json",
        "claude/skills/a/.env",
        "claude/projects/p/memory/../../x",
        "claude/projects/p/--dangerously-skip-permissions.jsonl",
        "launcher/evil.exe",
        "claude/CLAUDE.MD",
    ];
    let computer = new_computer();
    let pack = computer.root.path().join("bad.tar.gz");
    for (name, is_link) in names
        .map(|name| (name, false))
        .into_iter()
        .chain([("claude/rules/a", true)])
    {
        write_hostile_pack(&pack, name, is_link);
        assert!(plan_unpack(&pack, &computer.source, &[]).is_err(), "{name}");
        assert!(!computer.source.claude_dir.join("CLAUDE.md").exists());
    }
}

#[test]
fn folders_are_translated_between_systems() {
    let map = vec![
        ("C:\\Users\\a".to_string(), "/home/a".to_string()),
        ("C:\\Users\\a\\code".to_string(), "/srv/code".to_string()),
    ];
    let translate = |path| translate_path(path, &map);
    assert_eq!(
        translate("c:\\users\\A\\code\\x").as_deref(),
        Some("/srv/code/x")
    );
    assert_eq!(
        translate("C:/Users/a/docs").as_deref(),
        Some("/home/a/docs")
    );
    assert_eq!(translate("C:\\Users\\ab"), None);
    let back = vec![("/home/a".to_string(), "D:\\work".to_string())];
    assert_eq!(
        translate_path("/home/a/x/y", &back).as_deref(),
        Some("D:\\work\\x\\y")
    );
    assert_eq!(translate_path("/Home/a", &back), None);
    let line = r#"{"cwd":"C:\\Users\\a\\p","text":"\"cwd\":\"C:\\\\Users\\\\a\""}"#;
    assert_eq!(
        translate_line(line, "cwd", &map),
        r#"{"cwd":"/home/a/p","text":"\"cwd\":\"C:\\\\Users\\\\a\""}"#
    );
    assert_eq!(encode_folder("D:\\git clones\\İ_1"), "D--git-clones---1");
}

#[test]
fn a_long_name_is_never_cut_inside_a_letter() {
    let name = format!("claude/rules/{}\u{15f}.md", "a".repeat(86));
    let mut archive = Vec::new();
    super::tar::append_entry(&mut archive, &name, 1, &mut &b"x"[..]).unwrap();
    let mut input = &archive[..];
    let pax = super::tar::read_header(&mut input).unwrap().unwrap();
    let values = super::tar::read_pax_values(&mut input, pax.size).unwrap();
    assert_eq!(values.path.as_deref(), Some(name.as_str()));
    let short = super::tar::read_header(&mut input).unwrap().unwrap();
    assert!(name.starts_with(&short.name), "{}", short.name);
}

#[test]
fn a_key_in_a_header_is_left_out_and_other_text_stays() {
    let key = "k1".repeat(8);
    let scrub =
        |text: &str| super::secrets::scrub_text(text, super::secrets::Strictness::AnyRandomText);
    for (text, cleaned) in [
        ("X-API-Key: {key}", "X-API-Key: "),
        ("X-API-Key:{key}", "X-API-Key:"),
        ("X-Auth-Token: plainword", "X-Auth-Token: "),
        ("Authorization: token {key}", "Authorization: token "),
        ("Authorization: Basic {key}", "Authorization: Basic "),
        ("Authorization:Bearer {key}", "Authorization:Bearer "),
    ] {
        assert_eq!(scrub(&text.replace("{key}", &key)), cleaned);
    }
    for text in [
        "X-API-Key: ${KEY}",
        "Bash(gh auth token:*)",
        "jq '{tokens: .total}'",
        "read:org tokens:write",
        "http://secret-store:6379/0",
        "Accept: application/json",
    ] {
        assert_eq!(scrub(text), text);
    }
}
