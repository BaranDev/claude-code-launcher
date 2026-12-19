use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const PROFILE_GUID: &str = "{5b2f6c1e-8a4d-4f3b-9c7e-2d1a0e6f4b83}";

pub fn build_launch_expression(exe: Option<&Path>) -> String {
    match exe {
        Some(path) => format!("& '{}'", path.display().to_string().replace('\'', "''")),
        None => "claude-launcher".to_string(),
    }
}

pub fn build_fragment(shell: &Path, launch: &str, assets_dir: &Path) -> Value {
    json!({
        "profiles": [{
            "guid": PROFILE_GUID,
            "name": "Claude",
            "commandline": format!(
                "\"{}\" -NoLogo -NoExit -Command \"{launch}; if ($LASTEXITCODE -eq 10) {{ exit 0 }}\"",
                shell.display()
            ),
            "startingDirectory": "%USERPROFILE%",
            "icon": assets_dir.join("icon.png").display().to_string(),
            "tabColor": "#FF2A6D",
            "tabTitle": "CLAUDE",
            "colorScheme": "Claude",
            "font": { "face": "Cascadia Code", "size": 11 },
            "cursorShape": "filledBox",
            "padding": "10",
            "opacity": 90,
            "useAcrylic": true,
            "backgroundImage": assets_dir.join("bg.png").display().to_string(),
            "backgroundImageOpacity": 0.18,
            "backgroundImageStretchMode": "uniformToFill",
            "backgroundImageAlignment": "bottom"
        }],
        "schemes": [{
            "name": "Claude",
            "background": "#1A1528",
            "foreground": "#E8E3F5",
            "cursorColor": "#FF2A6D",
            "selectionBackground": "#495495",
            "black": "#262335",
            "red": "#FE4450",
            "green": "#72F1B8",
            "yellow": "#FEDE5D",
            "blue": "#2EE2FA",
            "purple": "#B967FF",
            "cyan": "#36F9F6",
            "white": "#E8E3F5",
            "brightBlack": "#848BBD",
            "brightRed": "#FF2A6D",
            "brightGreen": "#A6FFD6",
            "brightYellow": "#FFF59D",
            "brightBlue": "#8D98FC",
            "brightPurple": "#D06FF3",
            "brightCyan": "#9EFFFD",
            "brightWhite": "#FFFFFF"
        }]
    })
}

pub fn find_fragment_path(local_app_data: &Path) -> PathBuf {
    local_app_data
        .join("Microsoft")
        .join("Windows Terminal")
        .join("Fragments")
        .join("claude-code-launcher")
        .join("claude-code-launcher.json")
}

pub fn write_assets(assets_dir: &Path) -> io::Result<()> {
    fs::create_dir_all(assets_dir)?;
    fs::write(
        assets_dir.join("icon.png"),
        include_bytes!("../../assets/icon.png"),
    )?;
    fs::write(
        assets_dir.join("bg.png"),
        include_bytes!("../../assets/bg.png"),
    )
}

pub fn write_profile(
    local_app_data: &Path,
    assets_dir: &Path,
    shell: &Path,
    launch: &str,
) -> Result<(), String> {
    write_assets(assets_dir).map_err(|error| format!("could not write the assets: {error}"))?;
    let path = find_fragment_path(local_app_data);
    let folder = path.parent().unwrap_or(local_app_data);
    fs::create_dir_all(folder)
        .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    let text = serde_json::to_string_pretty(&build_fragment(shell, launch, assets_dir))
        .map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| format!("could not write {}: {error}", path.display()))
}

pub fn remove_profile(local_app_data: &Path) -> Result<(), String> {
    let path = find_fragment_path(local_app_data);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("could not remove {}: {error}", path.display())),
    }
    if let Some(folder) = path.parent() {
        let _ = fs::remove_dir(folder);
    }
    Ok(())
}

pub fn is_profile_on(local_app_data: &Path) -> bool {
    find_fragment_path(local_app_data).is_file()
}
