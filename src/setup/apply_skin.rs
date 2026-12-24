use std::fs;
use std::path::Path;

use crate::app::read_active_skin_name;
use crate::setup::env::SetupEnv;
use crate::setup::profile::{build_launch_expression, is_profile_on, write_profile};
use crate::skin::cache::fnv1a;
use crate::skin::{BUILTIN_SKIN_TOML, find_builtin_skin_bytes, load_skin, write_tab_marks};

fn find_stamp_file(launcher_dir: &Path) -> std::path::PathBuf {
    launcher_dir.join("applied-skin.txt")
}

fn read_builtin_bytes(name: &str) -> Vec<u8> {
    find_builtin_skin_bytes(name)
        .unwrap_or(BUILTIN_SKIN_TOML.as_bytes())
        .to_vec()
}

fn read_skin_file_bytes(name: &str, launcher_dir: &Path) -> Vec<u8> {
    let skins_dir = launcher_dir.join("skins");
    let package = skins_dir.join(format!("{name}.cclskin"));
    let folder_file = skins_dir.join(name).join("skin.toml");
    let path = match package.is_file() {
        true => package,
        false => folder_file,
    };
    fs::read(path).unwrap_or_else(|_| read_builtin_bytes(name))
}

fn build_stamp(name: &str, launcher_dir: &Path) -> String {
    let hash = fnv1a(&read_skin_file_bytes(name, launcher_dir));
    format!("{name}\n{hash:016x}\n{}\n", env!("CARGO_PKG_VERSION"))
}

pub fn needs_apply(launcher_dir: &Path) -> bool {
    let name = read_active_skin_name(launcher_dir);
    let saved = fs::read_to_string(find_stamp_file(launcher_dir)).ok();
    saved.as_deref() != Some(build_stamp(&name, launcher_dir).as_str())
}

fn write_terminal_profile(launcher_dir: &Path, env: &SetupEnv) -> Result<Vec<String>, String> {
    let local_app_data = env.find_local_app_data();
    if !is_profile_on(&local_app_data) {
        return Ok(Vec::new());
    }
    let exe = env
        .find_hook_exe()
        .ok_or("the ccl command is needed for the Terminal profile")?;
    let shell = env
        .find_shell()
        .ok_or("PowerShell was not found on your PATH")?;
    let (skin, _) = load_skin(&read_active_skin_name(launcher_dir), launcher_dir);
    write_profile(
        &local_app_data,
        &launcher_dir.join("assets"),
        &shell,
        &build_launch_expression(&env.find_starter(&exe)),
        &skin,
    )
}

pub fn apply_skin_in(launcher_dir: &Path, env: &SetupEnv) -> Result<Vec<String>, String> {
    let name = read_active_skin_name(launcher_dir);
    let (skin, _) = load_skin(&name, launcher_dir);
    write_tab_marks(launcher_dir, &skin.tab)
        .map_err(|error| format!("could not write the tab marks: {error}"))?;
    let warnings = match env.is_windows {
        true => write_terminal_profile(launcher_dir, env)?,
        false => Vec::new(),
    };
    fs::write(
        find_stamp_file(launcher_dir),
        build_stamp(&name, launcher_dir),
    )
    .map_err(|error| format!("could not save the applied skin: {error}"))?;
    Ok(warnings)
}

pub(super) fn join_warnings(warnings: &[String]) -> Option<String> {
    (!warnings.is_empty()).then(|| warnings.join(". "))
}

pub fn apply_active_skin(
    launcher_dir: &Path,
    local_app_data: Option<&Path>,
) -> Result<Option<String>, String> {
    let mut env = SetupEnv::detect(launcher_dir);
    if let Some(path) = local_app_data {
        env.local_app_data = Some(path.to_path_buf());
    }
    let warnings = apply_skin_in(launcher_dir, &env)?;
    Ok(join_warnings(&warnings))
}

pub fn apply_skin_quietly(launcher_dir: &Path) -> Option<String> {
    match apply_active_skin(launcher_dir, None) {
        Ok(warning) => warning,
        Err(error) => Some(format!("could not apply the skin: {error}")),
    }
}
