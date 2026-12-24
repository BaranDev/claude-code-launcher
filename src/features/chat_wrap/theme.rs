use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::color::{Rgb, is_light};

pub fn pick_matching_theme(chosen: &str, is_light_skin: bool) -> Option<String> {
    let swap = |from: &str, to: &str| {
        chosen
            .strip_prefix(from)
            .map(|variant| format!("{to}{variant}"))
    };
    match is_light_skin {
        true if chosen == "auto" => Some("light".to_string()),
        true => swap("dark", "light"),
        false => swap("light", "dark"),
    }
}

fn read_json(file: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn read_chosen_theme(launcher_dir: &Path) -> String {
    launcher_dir
        .parent()
        .and_then(|claude_dir| read_json(&claude_dir.join("settings.json")))
        .and_then(|settings| settings["theme"].as_str().map(str::to_string))
        .unwrap_or_else(|| "auto".to_string())
}

fn write_themed_settings(
    launcher_dir: &Path,
    settings_file: Option<&Path>,
    theme: &str,
) -> Option<PathBuf> {
    let mut settings = match settings_file {
        Some(file) => read_json(file)?,
        None => json!({}),
    };
    settings
        .as_object_mut()?
        .insert("theme".to_string(), json!(theme));
    let file = launcher_dir.join("chat-settings.json");
    fs::write(&file, settings.to_string()).ok()?;
    Some(file)
}

pub fn match_theme(args: Vec<OsString>, base: Rgb, launcher_dir: &Path) -> Vec<OsString> {
    let is_attached = args.first().is_some_and(|arg| arg == "attach");
    let theme = pick_matching_theme(&read_chosen_theme(launcher_dir), is_light(base));
    let Some(theme) = theme.filter(|_| !is_attached) else {
        return args;
    };
    let place = args.iter().position(|arg| arg == "--settings");
    let settings_file = place.and_then(|place| args.get(place + 1)).map(Path::new);
    let Some(file) = write_themed_settings(launcher_dir, settings_file, &theme) else {
        return args;
    };
    let mut args = args;
    match place {
        Some(place) => args[place + 1] = file.into_os_string(),
        None => args
            .splice(0..0, ["--settings".into(), file.into_os_string()])
            .for_each(drop),
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: Rgb = Rgb(255, 243, 248);
    const DARK: Rgb = Rgb(26, 21, 40);

    #[test]
    fn a_theme_is_changed_only_when_it_does_not_match_the_skin() {
        let cases = [
            ("auto", true, Some("light")),
            ("dark", true, Some("light")),
            ("dark-daltonized", true, Some("light-daltonized")),
            ("dark-ansi", true, Some("light-ansi")),
            ("light", true, None),
            ("custom:mine", true, None),
            ("light", false, Some("dark")),
            ("light-ansi", false, Some("dark-ansi")),
            ("auto", false, None),
            ("dark", false, None),
            ("custom:mine", false, None),
        ];
        for (chosen, is_light_skin, expected) in cases {
            let theme = pick_matching_theme(chosen, is_light_skin);
            assert_eq!(theme.as_deref(), expected, "{chosen} {is_light_skin}");
        }
    }

    struct Rig {
        claude_dir: tempfile::TempDir,
    }

    impl Rig {
        fn new(settings: &str) -> Rig {
            let claude_dir = tempfile::tempdir().unwrap();
            fs::create_dir(claude_dir.path().join("launcher")).unwrap();
            fs::write(claude_dir.path().join("settings.json"), settings).unwrap();
            Rig { claude_dir }
        }

        fn launcher_dir(&self) -> PathBuf {
            self.claude_dir.path().join("launcher")
        }

        fn start(&self, args: &[&str], base: Rgb) -> Vec<String> {
            let args = args.iter().map(OsString::from).collect();
            match_theme(args, base, &self.launcher_dir())
                .into_iter()
                .map(|arg| arg.into_string().unwrap())
                .collect()
        }
    }

    #[test]
    fn the_theme_joins_the_hooks_and_the_users_settings_stay() {
        let chosen = r#"{"theme":"dark"}"#;
        let rig = Rig::new(chosen);
        let hooks = rig.launcher_dir().join("hooks.json");
        fs::write(&hooks, r#"{"hooks":{"Stop":[]}}"#).unwrap();
        let args = rig.start(
            &["--settings", hooks.to_str().unwrap(), "--resume", "a"],
            LIGHT,
        );
        assert_eq!(
            [&args[0], &args[2], &args[3]],
            ["--settings", "--resume", "a"]
        );
        assert_eq!(
            read_json(Path::new(&args[1])).unwrap(),
            json!({ "hooks": { "Stop": [] }, "theme": "light" })
        );
        let kept = fs::read_to_string(rig.claude_dir.path().join("settings.json")).unwrap();
        assert_eq!(kept, chosen);
    }

    #[test]
    fn a_chat_without_hooks_gets_the_theme_too() {
        let rig = Rig::new("{}");
        let args = rig.start(&["--resume", "a"], LIGHT);
        assert_eq!(
            [&args[0], &args[2], &args[3]],
            ["--settings", "--resume", "a"]
        );
        assert_eq!(
            read_json(Path::new(&args[1])).unwrap(),
            json!({ "theme": "light" })
        );
    }

    #[test]
    fn nothing_changes_when_the_theme_fits_or_the_chat_already_runs() {
        let rig = Rig::new("{}");
        assert_eq!(rig.start(&["--resume", "a"], DARK), ["--resume", "a"]);
        assert_eq!(rig.start(&["attach", "a"], LIGHT), ["attach", "a"]);
        let broken = ["--settings", "/no/such/file"];
        assert_eq!(rig.start(&broken, LIGHT), broken);
        assert!(!rig.launcher_dir().join("chat-settings.json").exists());
    }
}
