use super::{Manifest, UnpackReport};

pub fn name_item(name: &str) -> String {
    let inner = name.strip_prefix("claude/").unwrap_or(name);
    let mut parts = inner.splitn(3, '/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("skills"), Some(skill), Some(_)) => format!("skill {skill}"),
        _ => inner.to_string(),
    }
}

pub fn build_checklist(manifest: &Manifest, report: &UnpackReport) -> Vec<String> {
    let sign_in = "Sign in to Claude on this computer.".to_string();
    let keys = manifest
        .blanked_keys
        .iter()
        .map(|place| format!("Fill in the key for {place}"));
    let plugins = manifest
        .plugins
        .iter()
        .map(|plugin| format!("Install the plugin {plugin}"));
    let mut left_out: Vec<String> = report
        .left_out_programs
        .iter()
        .map(|name| name_item(name))
        .collect();
    left_out.dedup();
    let programs = left_out
        .iter()
        .map(|name| format!("Left out because it can run programs or steer Claude, {name}"));
    let folders = report
        .missing_folders
        .iter()
        .map(|folder| format!("This folder is not on this computer, {folder}"));
    std::iter::once(sign_in)
        .chain(keys)
        .chain(plugins)
        .chain(programs)
        .chain(folders)
        .collect()
}
