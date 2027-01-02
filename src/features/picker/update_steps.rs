use super::{Outcome, Picker};
use crate::features::chat_tabs::host::TabHost;
use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::profiles::find_chosen_dir;
use crate::setup::update::InstallKind;
use crate::updates::apply::describe_update_failure;
use crate::updates::install::RestartOffer;
use crate::updates::offer::UpdateSession;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum InstallStep {
    Nothing,
    Redraw,
    Restart,
}

pub(super) fn start_update(
    picker: &mut Picker,
    updates: &mut UpdateSession,
    latest: String,
) -> Option<Outcome> {
    let is_quiet = matches!(updates.kind, InstallKind::Npm | InstallKind::Installer);
    if !is_quiet || !updates.start_install(&latest) {
        return Some(Outcome::Update { latest });
    }
    picker.show_notice(&format!("Installing {latest} behind the scenes. Go on."));
    None
}

pub(super) fn build_restart_screen(title: &str, open_chats: usize) -> ListScreen<'_> {
    let intro = match open_chats {
        0 => Vec::new(),
        1 => vec!["Your open chat comes back by itself.".to_string()],
        count => vec![format!("Your {count} open chats come back by themselves.")],
    };
    let warning = "A server or script that a chat left running stops.".to_string();
    ListScreen {
        close_label: "later",
        ..ListScreen::new(
            title,
            intro
                .into_iter()
                .chain((open_chats > 0).then_some(warning))
                .collect(),
            vec![
                ListEntry::new("Restart now", "takes a few seconds"),
                ListEntry::new("Later", "you get it the next time you open the launcher"),
            ],
        )
    }
}

fn describe_installed(version: &str, is_in_profile: bool) -> String {
    let next = match is_in_profile {
        true => "You get it the next time you open the launcher.",
        false => "You can restart when your chats are done.",
    };
    format!("{version} is installed. {next}")
}

fn report_result(picker: &mut Picker, tabs: &TabHost, updates: &mut UpdateSession) {
    if picker.is_asking() {
        return;
    }
    match updates.install.poll() {
        Some(Ok(version)) if !tabs.can_restart() => {
            picker.show_notice(&describe_installed(&version, find_chosen_dir().is_some()));
        }
        Some(Err(reason)) => {
            picker.show_error(describe_update_failure(&reason, env!("CARGO_PKG_VERSION")))
        }
        _ => {}
    }
}

pub(super) fn follow_install(
    stage: &mut Stage,
    picker: &mut Picker,
    tabs: &TabHost,
    updates: &mut UpdateSession,
    is_idle: bool,
) -> InstallStep {
    report_result(picker, tabs, updates);
    let Some(version) = updates.install.find_offer() else {
        return InstallStep::Nothing;
    };
    if !is_idle || picker.is_busy() || !tabs.can_restart() {
        return InstallStep::Nothing;
    }
    let title = format!("{version} is ready");
    let screen = build_restart_screen(&title, tabs.count_open());
    let is_accepted = run_list(stage, &screen, 0) == ListEnd::Picked(0);
    updates.install.offer = match is_accepted {
        true => RestartOffer::Blocked,
        false => RestartOffer::Later,
    };
    match is_accepted {
        true => InstallStep::Restart,
        false => InstallStep::Redraw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::picker::tests::sample_chats;
    use crate::setup::update::InstallKind;
    use crate::skin::builtin_skin;
    use crate::term::input::Input;
    use crate::term::{ColorMode, Painter};
    use crate::updates::install::InstallPlan;
    use crossterm::event::{KeyCode, KeyEvent};

    #[test]
    fn typed_words_hold_the_restart_box_back() {
        let chats = sample_chats();
        let mut picker = Picker::new();
        picker.open(&chats);
        assert!(!picker.is_busy());
        let layout = picker.find_layout((120, 40), true);
        let letter = Input::Key(KeyEvent::from(KeyCode::Char('a')));
        picker.handle(letter, &chats, &layout, std::path::Path::new("/"));
        assert!(picker.is_busy());
    }

    #[test]
    fn a_question_stays_until_it_is_answered() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("updating.lock"), "").unwrap();
        let painter = Painter::new(ColorMode::TrueColor, true);
        let tabs = TabHost::new(root.path(), &builtin_skin(), painter);
        let (_sender, receiver) = std::sync::mpsc::channel();
        let mut updates = UpdateSession::with_receiver(InstallKind::Npm, receiver);
        updates.install.start(InstallPlan {
            kind: InstallKind::Npm,
            exe: root.path().join("claude-launcher"),
            latest: "9.9.9".to_string(),
            launcher_dir: root.path().to_path_buf(),
        });
        let mut picker = Picker::new();
        picker.create_target = Some(root.path().join("new"));
        let wait = std::time::Duration::from_millis(300);
        std::thread::sleep(wait);
        report_result(&mut picker, &tabs, &mut updates);
        assert!(picker.is_asking() && picker.message.is_none());
        picker.create_target = None;
        for _ in 0..50 {
            report_result(&mut picker, &tabs, &mut updates);
            if picker.message.is_some() {
                return;
            }
            std::thread::sleep(wait);
        }
        panic!("the result was never shown");
    }

    #[test]
    fn a_profile_waits_for_the_next_start_and_not_for_its_chats() {
        let in_profile = describe_installed("9.9.9", true);
        assert!(in_profile.contains("next time you open"), "{in_profile}");
        let busy = describe_installed("9.9.9", false);
        assert!(busy.contains("when your chats are done"), "{busy}");
    }

    #[test]
    fn the_restart_box_counts_the_chats_that_come_back() {
        assert!(build_restart_screen("9.9.9 is ready", 0).intro.is_empty());
        let one = build_restart_screen("9.9.9 is ready", 1).intro.join(" ");
        assert!(one.contains("Your open chat comes back"), "{one}");
        let three = build_restart_screen("9.9.9 is ready", 3).intro.join(" ");
        assert!(three.contains("Your 3 open chats come back"), "{three}");
        assert!(three.contains("A server or script"), "{three}");
    }
}
