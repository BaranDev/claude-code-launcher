use std::path::Path;

use crate::features::sign_in::sign_in;
use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

const LATER: &str = "You are not signed in to Claude. Sign in any time in Ctrl+O, under Accounts.";

fn build_login_screen() -> ListScreen<'static> {
    ListScreen {
        close_label: "later",
        ..ListScreen::new(
            "You are not signed in",
            vec!["Claude needs your login. Your browser opens, and you come back here when you are done.".to_string()],
            vec![
                ListEntry::new("Sign in now", "opens your browser"),
                ListEntry::new("Later", "in Ctrl+O, under Accounts"),
            ],
        )
    }
}

pub fn offer_sign_in(
    session: &mut Session,
    (colors, painter): (&Colors, &Painter),
    launcher_dir: &Path,
) -> Result<(), String> {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    if run_list(&mut stage, &build_login_screen(), 0) != ListEnd::Picked(0) {
        return Err(LATER.to_string());
    }
    let dir = launcher_dir.parent().unwrap_or(launcher_dir);
    sign_in(&mut stage, launcher_dir, dir)
        .map(|_| ())
        .map_err(|problem| format!("{problem}. Try again in Ctrl+O, under Accounts."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::tools::list_screen::place_list;
    use crate::skin::builtin_skin;
    use crate::term::ColorMode;

    #[test]
    fn the_notice_signs_in_right_there_and_never_sends_you_to_another_terminal() {
        let painter = Painter::new(ColorMode::TrueColor, true);
        let colors = builtin_skin().colors;
        let screen = build_login_screen();
        let place = |size| place_list(&screen, screen.title, 0, size, &colors, &painter);
        let shown = place((140, 30)).rows.join("\n");
        assert!(shown.contains("Sign in now"));
        assert!(!shown.contains("terminal"));
        for width in 1..=100 {
            for height in 1..=20 {
                assert!(place((width, height)).rows.len() <= height);
            }
        }
    }
}
