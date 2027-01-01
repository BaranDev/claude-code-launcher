use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::{Map, Value, json};

use super::folders::encode_folder;
use super::names;
use super::secrets::{Strictness, blank_keys};
use super::{PackContent, PackFile, PackPlan, PackSource, PackWhat};
use crate::chats::Chat;
use crate::profiles::{find_shared_dir, list_account_dirs};
use crate::skills::OUR_SKILLS;
use crate::skills::plugin::{PLUGIN, is_our_plugin};

fn add_file(plan: &mut PackPlan, name: String, path: &Path) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let is_real_name_denied = fs::canonicalize(path).ok().is_some_and(|real| {
        real.file_name()
            .is_some_and(|file| names::is_denied_file(&file.to_string_lossy()))
    });
    if !metadata.is_file() || is_real_name_denied || !names::is_known_place(&name) {
        return;
    }
    plan.files.push(PackFile {
        name,
        size: metadata.len(),
        content: PackContent::Disk(path.to_path_buf()),
    });
}

fn add_bytes(plan: &mut PackPlan, name: &str, bytes: Vec<u8>) {
    plan.files.push(PackFile {
        name: name.to_string(),
        size: bytes.len() as u64,
        content: PackContent::Bytes(bytes),
    });
}

fn leads_outside(path: &Path, folder: &Path) -> bool {
    let (Ok(real), Ok(parent)) = (path.canonicalize(), folder.canonicalize()) else {
        return true;
    };
    !real.starts_with(parent)
}

fn add_tree(plan: &mut PackPlan, prefix: &str, folder: &Path, depth: usize) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path();
        let inner = format!("{prefix}/{name}");
        if leads_outside(&path, folder) {
            plan.skipped_links.push(inner);
            continue;
        }
        match path.is_dir() {
            true if depth < 32 && !names::is_denied_folder(&name) => {
                add_tree(plan, &inner, &path, depth + 1);
            }
            true => {}
            false => add_file(plan, inner, &path),
        }
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn add_json(plan: &mut PackPlan, name: &str, value: &Value) {
    let Ok(bytes) = serde_json::to_vec_pretty(value) else {
        return;
    };
    add_bytes(plan, name, bytes);
}

fn add_settings(plan: &mut PackPlan, claude_dir: &Path) {
    let Some(mut settings) = read_json(&claude_dir.join("settings.json")) else {
        return;
    };
    blank_keys(
        &mut settings,
        "settings.json",
        Strictness::AnyRandomText,
        &mut plan.blanked,
    );
    add_json(plan, names::SETTINGS, &settings);
}

fn add_plugin_lists(plan: &mut PackPlan, claude_dir: &Path) {
    for file in ["installed_plugins.json", "known_marketplaces.json"] {
        let Some(mut value) = read_json(&claude_dir.join("plugins").join(file)) else {
            continue;
        };
        blank_keys(
            &mut value,
            file,
            Strictness::KnownKeysOnly,
            &mut plan.blanked,
        );
        let installed = value["plugins"].as_object();
        plan.plugins
            .extend(installed.into_iter().flat_map(Map::keys).cloned());
        add_json(plan, &format!("claude/plugins/{file}"), &value);
    }
}

fn blank_servers(servers: &Value, plan: &mut PackPlan) -> Map<String, Value> {
    let mut cleaned = servers.as_object().cloned().unwrap_or_default();
    for (name, server) in &mut cleaned {
        let label = format!("MCP server {name}");
        blank_keys(server, &label, Strictness::AnyRandomText, &mut plan.blanked);
    }
    cleaned
}

fn add_mcp_servers(plan: &mut PackPlan, claude_json: &Path) {
    let Some(root) = read_json(claude_json) else {
        return;
    };
    let global = blank_servers(&root["mcpServers"], plan);
    let mut projects = Map::new();
    for (folder, project) in root["projects"].as_object().into_iter().flatten() {
        let servers = blank_servers(&project["mcpServers"], plan);
        if !servers.is_empty() {
            projects.insert(folder.clone(), json!({ "mcpServers": servers }));
        }
    }
    if global.is_empty() && projects.is_empty() {
        return;
    }
    add_json(
        plan,
        names::MCP,
        &json!({ "mcpServers": global, "projects": projects }),
    );
}

fn list_folder_names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    found.sort();
    found
}

fn add_memories(plan: &mut PackPlan, source: &PackSource) {
    let projects = source.claude_dir.join("projects");
    let known = read_json(&source.claude_json).unwrap_or_default();
    for folder in list_folder_names(&projects) {
        let memory = projects.join(&folder).join("memory");
        let count_before = plan.files.len();
        add_tree(
            plan,
            &format!("claude/projects/{folder}/memory"),
            &memory,
            0,
        );
        if plan.files.len() == count_before {
            continue;
        }
        let dirs = known["projects"]
            .as_object()
            .into_iter()
            .flat_map(Map::keys);
        let matching = dirs.filter(|dir| encode_folder(dir) == folder).cloned();
        plan.project_folders.extend(matching);
    }
}

fn leave_out_our_skills(plan: &mut PackPlan) {
    let root = format!("claude/skills/{PLUGIN}/");
    let ours = OUR_SKILLS.map(|skill| format!("{root}skills/{}/", skill.name));
    let is_ours = |name: &str| ours.iter().any(|folder| name.starts_with(folder));
    plan.files.retain(|file| !is_ours(&file.name));
    let manifest = format!("{root}.claude-plugin/plugin.json");
    let mut others = plan.files.iter().filter(|file| file.name != manifest);
    if !others.any(|file| file.name.starts_with(&root)) {
        plan.files.retain(|file| file.name != manifest);
    }
}

fn add_setup(plan: &mut PackPlan, source: &PackSource) {
    let claude = &source.claude_dir;
    add_settings(plan, claude);
    for file in ["CLAUDE.md", "keybindings.json"] {
        add_file(plan, format!("claude/{file}"), &claude.join(file));
    }
    for tree in ["rules", "skills", "agents", "commands", "output-styles"] {
        add_tree(plan, &format!("claude/{tree}"), &claude.join(tree), 0);
    }
    if is_our_plugin(claude) {
        leave_out_our_skills(plan);
    }
    add_memories(plan, source);
    add_plugin_lists(plan, claude);
    add_mcp_servers(plan, &source.claude_json);
    let launcher = &source.launcher_dir;
    let shared = find_shared_dir(launcher);
    for (folder, file) in [
        (launcher, "settings.toml"),
        (&shared, "groups.toml"),
        (&shared, "saved-tabs.toml"),
    ] {
        add_file(plan, format!("launcher/{file}"), &folder.join(file));
    }
    add_tree(plan, "launcher/skins", &launcher.join("skins"), 0);
}

fn add_transcript(plan: &mut PackPlan, transcript: &Path) {
    let folder = transcript.parent().and_then(Path::file_name);
    let (Some(folder), Some(id)) = (folder, transcript.file_stem()) else {
        return;
    };
    let (folder, id) = (folder.to_string_lossy(), id.to_string_lossy());
    let base = format!("claude/projects/{folder}/{id}");
    add_file(plan, format!("{base}.jsonl"), transcript);
    add_tree(plan, &base, &transcript.with_extension(""), 0);
}

fn add_chat(plan: &mut PackPlan, chat: &Chat) {
    if !chat.transcript.is_file() {
        return;
    }
    plan.chat_count += 1;
    add_transcript(plan, &chat.transcript);
    for older in &chat.previous_transcripts {
        add_transcript(plan, older);
    }
    if !chat.dir.is_empty() {
        plan.project_folders.push(chat.dir.clone());
    }
}

fn read_history_of(claude_dir: &Path, ids: &HashSet<&str>) -> Vec<u8> {
    let mut kept = Vec::new();
    let Ok(file) = fs::File::open(claude_dir.join("history.jsonl")) else {
        return kept;
    };
    for line in BufReader::new(file).split(b'\n').map_while(Result::ok) {
        let value: Value = serde_json::from_slice(&line).unwrap_or_default();
        let is_wanted = value["sessionId"]
            .as_str()
            .is_some_and(|id| ids.contains(id));
        if is_wanted {
            kept.extend_from_slice(&line);
            kept.push(b'\n');
        }
    }
    kept
}

fn add_history(plan: &mut PackPlan, source: &PackSource, ids: &HashSet<&str>) {
    let kept: Vec<u8> = list_account_dirs(&source.launcher_dir)
        .iter()
        .flat_map(|claude_dir| read_history_of(claude_dir, ids))
        .collect();
    if !kept.is_empty() {
        add_bytes(plan, names::HISTORY, kept);
    }
}

fn choose_chats<'a>(chats: &'a [Chat], what: &PackWhat) -> Vec<&'a Chat> {
    let is_chosen = |chat: &&Chat| match what {
        PackWhat::Setup => false,
        PackWhat::SetupAndChats(ids) => ids.contains(&chat.id),
        PackWhat::Everything => true,
        PackWhat::OneChat(id) => chat.id == *id,
    };
    chats.iter().filter(is_chosen).collect()
}

fn remove_repeats(list: &mut Vec<String>) {
    let unique: BTreeSet<String> = list.drain(..).collect();
    list.extend(unique);
}

pub fn plan_pack(source: &PackSource, chats: &[Chat], what: &PackWhat) -> PackPlan {
    let mut plan = PackPlan::default();
    if !matches!(what, PackWhat::OneChat(_)) {
        add_setup(&mut plan, source);
    }
    let chosen = choose_chats(chats, what);
    for chat in &chosen {
        add_chat(&mut plan, chat);
    }
    let ids: HashSet<&str> = chosen
        .iter()
        .flat_map(|chat| std::iter::once(&chat.id).chain(&chat.previous_ids))
        .map(String::as_str)
        .collect();
    add_history(&mut plan, source, &ids);
    let mut seen = HashSet::new();
    plan.files.retain(|file| seen.insert(file.name.clone()));
    remove_repeats(&mut plan.project_folders);
    plan.total_bytes = plan.files.iter().map(|file| file.size).sum();
    plan
}
