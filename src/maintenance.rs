use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::app::find_launcher_dir;
use crate::launch::find_own_exe;
use crate::setup::env::SetupEnv;
use crate::setup::uninstall::{Targets, remove_from_user_path, schedule_cleanup};
use crate::setup::update::{
    InstallKind, classify_install, describe_manual_update, fetch_latest_version, is_newer,
    run_installer_and_clean_up,
};

fn find_launcher_dir_or_report() -> Option<PathBuf> {
    let found = find_launcher_dir();
    if found.is_none() {
        eprintln!("claude-launcher: could not find your home folder");
    }
    found
}

fn ask(question: &str) -> String {
    print!("{question}");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    let _ = io::stdin().lock().read_line(&mut answer);
    answer
}

pub fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

pub fn is_no(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "n" | "no")
}

fn print_errors(errors: &[String]) {
    for error in errors {
        eprintln!("claude-launcher: {error}");
    }
}

fn print_npm_hint() {
    let is_npm = find_own_exe().is_ok_and(|exe| exe.to_string_lossy().contains("node_modules"));
    if is_npm {
        println!("Now remove the npm package: npm rm -g @barandev/claude-launcher");
    }
}

fn ask_to_remove(leftovers: &[String]) -> bool {
    println!("claude-launcher uninstall removes:");
    for line in leftovers {
        println!("  {line}");
    }
    is_yes(&ask(
        "Close other launcher windows first. Remove all of this? [y/N] ",
    ))
}

fn report_removal(targets: &Targets, busy: &[PathBuf], errors: &[String]) -> i32 {
    print_errors(errors);
    let cleanup = (!busy.is_empty()).then(|| schedule_cleanup(busy, &targets.install_dir));
    if let Some(Err(error)) = cleanup {
        eprintln!("claude-launcher: {error}");
        return 1;
    }
    if !busy.is_empty() {
        println!("The running launcher file goes away once this program exits.");
    }
    match errors.is_empty() {
        true => {
            println!("claude-launcher is uninstalled.");
            0
        }
        false => 1,
    }
}

fn detect_targets_or_report() -> Option<Targets> {
    let targets = Targets::detect(&find_launcher_dir_or_report()?);
    if let Some(note) = targets.describe_user_skill() {
        println!("{note}");
    }
    Some(targets)
}

pub fn run_uninstall() -> i32 {
    let Some(targets) = detect_targets_or_report() else {
        return 1;
    };
    let leftovers = targets.list_leftovers();
    if leftovers.is_empty() {
        println!("Nothing to remove.");
        print_npm_hint();
        return 0;
    }
    if !ask_to_remove(&leftovers) {
        println!("Nothing removed.");
        return 1;
    }
    let removal = targets.remove_leftovers(&remove_from_user_path);
    let code = report_removal(&targets, &removal.busy, &removal.errors);
    for line in targets.describe_kept_folders() {
        println!("{line}");
    }
    print_npm_hint();
    code
}

fn ask_to_reset() -> bool {
    println!("claude-launcher reset puts the launcher back to its first run:");
    println!("  skin, animations and tab status go back to the defaults");
    println!("  the welcome screen shows again on the next start");
    println!("  the picture cache is cleared");
    println!("  the launcher's tab status hooks leave ~/.claude/settings.json");
    println!("Your groups, saved tabs and deleted chats stay.");
    println!("The ccl command, your PATH and the Windows Terminal profile stay too.");
    is_yes(&ask("Close other launcher windows first. Reset? [y/N] "))
}

fn ask_to_keep_skins(targets: &Targets) -> bool {
    if !targets.has_skins() {
        return true;
    }
    let skins = targets.launcher_dir.join("skins");
    !is_no(&ask(&format!(
        "Keep your skins in {}? [Y/n] ",
        skins.display()
    )))
}

pub fn run_reset() -> i32 {
    let Some(targets) = detect_targets_or_report() else {
        return 1;
    };
    if !ask_to_reset() {
        println!("Nothing changed.");
        return 1;
    }
    let errors = targets.reset_launcher(ask_to_keep_skins(&targets));
    print_errors(&errors);
    match errors.is_empty() {
        true => {
            println!("Reset done. The welcome screen shows on the next start.");
            0
        }
        false => 1,
    }
}

fn install_update(exe: &Path, install_dir: &Path, latest: &str) -> i32 {
    let current = env!("CARGO_PKG_VERSION");
    println!("Updating claude-launcher {current} -> {latest}");
    let run = run_installer_and_clean_up(exe, install_dir);
    if let Some(error) = run.cleanup_failure {
        eprintln!("claude-launcher: {error}");
    }
    if let Err(error) = run.installed {
        eprintln!("claude-launcher: {error}");
        return 1;
    }
    println!("Updated to claude-launcher {latest}.");
    0
}

pub fn run_update() -> i32 {
    let Some(launcher_dir) = find_launcher_dir_or_report() else {
        return 1;
    };
    let Ok(exe) = find_own_exe() else {
        eprintln!("claude-launcher: could not find the launcher program");
        return 1;
    };
    let install_dir = SetupEnv::detect(&launcher_dir).find_install_dir();
    let kind = classify_install(&exe, &install_dir);
    if kind == InstallKind::Npx {
        println!("{}", describe_manual_update(kind));
        return 0;
    }
    let latest = match fetch_latest_version() {
        Ok(latest) => latest,
        Err(error) => {
            eprintln!("claude-launcher: could not check for updates: {error}");
            return 1;
        }
    };
    let current = env!("CARGO_PKG_VERSION");
    if !is_newer(&latest, current) {
        println!("claude-launcher {current} is the newest version.");
        return 0;
    }
    if kind != InstallKind::Installer {
        println!("claude-launcher {latest} is out, you have {current}.");
        println!("{}", describe_manual_update(kind));
        return 0;
    }
    install_update(&exe, &install_dir, &latest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_y_or_yes_confirms() {
        for answer in ["y\n", "Y", " yes \r\n", "YES"] {
            assert!(is_yes(answer), "{answer:?}");
        }
        for answer in ["", "\n", "n", "no", "yep", "y y"] {
            assert!(!is_yes(answer), "{answer:?}");
        }
    }

    #[test]
    fn only_n_or_no_declines() {
        for answer in ["n\n", "N", " no \r\n"] {
            assert!(is_no(answer), "{answer:?}");
        }
        for answer in ["", "\n", "y", "yes", "nope"] {
            assert!(!is_no(answer), "{answer:?}");
        }
    }
}
