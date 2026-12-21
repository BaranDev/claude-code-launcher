use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::color::Rgb;
use crate::skin::terminal_pictures::find_picture_problem;
use crate::skin::{Colors, Skin, TerminalLook, TerminalScheme};

pub const CLAUDE_PROFILE_GUID: &str = "{5b2f6c1e-8a4d-4f3b-9c7e-2d1a0e6f4b83}";

pub fn build_launch_expression(exe: &Path) -> String {
    format!("& '{}'", exe.display().to_string().replace('\'', "''"))
}

fn format_hex(color: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", color.0, color.1, color.2)
}

pub fn derive_scheme(colors: &Colors) -> TerminalScheme {
    TerminalScheme {
        background: colors.background,
        foreground: colors.text,
        cursor: colors.accent,
        selection: colors.border_footer,
        black: Rgb(38, 35, 53),
        red: Rgb(254, 68, 80),
        green: Rgb(114, 241, 184),
        yellow: Rgb(254, 222, 93),
        blue: Rgb(46, 226, 250),
        purple: colors.border_list,
        cyan: colors.border_details,
        white: colors.text,
        bright_black: colors.dim,
        bright_red: colors.accent,
        bright_green: Rgb(166, 255, 214),
        bright_yellow: Rgb(255, 245, 157),
        bright_blue: Rgb(141, 152, 252),
        bright_purple: Rgb(208, 111, 243),
        bright_cyan: Rgb(158, 255, 253),
        bright_white: Rgb(255, 255, 255),
    }
}

fn build_scheme(scheme: &TerminalScheme) -> Value {
    json!({
        "name": "Claude",
        "background": format_hex(scheme.background),
        "foreground": format_hex(scheme.foreground),
        "cursorColor": format_hex(scheme.cursor),
        "selectionBackground": format_hex(scheme.selection),
        "black": format_hex(scheme.black),
        "red": format_hex(scheme.red),
        "green": format_hex(scheme.green),
        "yellow": format_hex(scheme.yellow),
        "blue": format_hex(scheme.blue),
        "purple": format_hex(scheme.purple),
        "cyan": format_hex(scheme.cyan),
        "white": format_hex(scheme.white),
        "brightBlack": format_hex(scheme.bright_black),
        "brightRed": format_hex(scheme.bright_red),
        "brightGreen": format_hex(scheme.bright_green),
        "brightYellow": format_hex(scheme.bright_yellow),
        "brightBlue": format_hex(scheme.bright_blue),
        "brightPurple": format_hex(scheme.bright_purple),
        "brightCyan": format_hex(scheme.bright_cyan),
        "brightWhite": format_hex(scheme.bright_white)
    })
}

pub fn build_fragment(
    shell: &Path,
    launch: &str,
    assets_dir: &Path,
    look: &TerminalLook,
    colors: &Colors,
) -> Value {
    let scheme = look.scheme.clone().unwrap_or_else(|| derive_scheme(colors));
    json!({
        "profiles": [{
            "guid": CLAUDE_PROFILE_GUID,
            "name": "Claude",
            "commandline": format!(
                "\"{}\" -NoLogo -NoExit -Command \"{launch}; if ($LASTEXITCODE -eq 10) {{ exit 0 }}\"",
                shell.display()
            ),
            "startingDirectory": "%USERPROFILE%",
            "icon": assets_dir.join("icon.png").display().to_string(),
            "tabColor": format_hex(colors.accent),
            "tabTitle": "CLAUDE",
            "colorScheme": "Claude",
            "font": { "face": look.font, "size": look.font_size },
            "cursorShape": "filledBox",
            "padding": "10",
            "opacity": look.opacity,
            "useAcrylic": look.acrylic,
            "backgroundImage": assets_dir.join("bg.png").display().to_string(),
            "backgroundImageOpacity": (f64::from(look.background_opacity) * 10_000.0).round() / 10_000.0,
            "backgroundImageStretchMode": "uniformToFill",
            "backgroundImageAlignment": "bottom"
        }],
        "schemes": [build_scheme(&scheme)]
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

fn pick_picture(
    skin: &Skin,
    key: &str,
    file: Option<&String>,
    bundled: &[u8],
) -> (Vec<u8>, Option<String>) {
    let Some(file) = file else {
        return (bundled.to_vec(), None);
    };
    match find_picture_problem(skin, file) {
        Ok(bytes) => (bytes, None),
        Err(problem) => (
            bundled.to_vec(),
            Some(format!("{key} {problem}, using the bundled picture")),
        ),
    }
}

pub fn write_assets_for(assets_dir: &Path, skin: &Skin) -> io::Result<Vec<String>> {
    let (icon, icon_warning) = pick_picture(
        skin,
        "terminal.icon",
        skin.terminal.icon.as_ref(),
        include_bytes!("../../assets/icon.png"),
    );
    let (background, background_warning) = pick_picture(
        skin,
        "terminal.background",
        skin.terminal.background.as_ref(),
        include_bytes!("../../assets/bg.png"),
    );
    fs::create_dir_all(assets_dir)?;
    fs::write(assets_dir.join("icon.png"), icon)?;
    fs::write(assets_dir.join("bg.png"), background)?;
    Ok(icon_warning.into_iter().chain(background_warning).collect())
}

pub fn write_profile(
    local_app_data: &Path,
    assets_dir: &Path,
    shell: &Path,
    launch: &str,
    skin: &Skin,
) -> Result<Vec<String>, String> {
    let warnings = write_assets_for(assets_dir, skin)
        .map_err(|error| format!("could not write the assets: {error}"))?;
    let path = find_fragment_path(local_app_data);
    let folder = path.parent().unwrap_or(local_app_data);
    fs::create_dir_all(folder)
        .map_err(|error| format!("could not create {}: {error}", folder.display()))?;
    let fragment = build_fragment(shell, launch, assets_dir, &skin.terminal, &skin.colors);
    let text = serde_json::to_string_pretty(&fragment).map_err(|error| error.to_string())?;
    fs::write(&path, text)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(warnings)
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
