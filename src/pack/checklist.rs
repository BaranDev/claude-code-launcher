use super::{Manifest, UnpackReport};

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
    let programs = report
        .left_out_programs
        .iter()
        .map(|name| format!("Left out because it runs programs, {name}"));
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
