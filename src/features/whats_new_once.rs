use std::path::Path;

use crate::features::whats_new::{
    WhatsNewNeed, build_whats_new_page, decide_whats_new, run_whats_new,
};
use crate::settings::{Settings, describe_save_failure};
use crate::skin::Skin;
use crate::term::Painter;
use crate::term::session::Session;

pub fn show_whats_new_once(
    session: &mut Session,
    settings: &mut Settings,
    launcher_dir: &Path,
    skin: &Skin,
) -> Option<String> {
    let current = env!("CARGO_PKG_VERSION");
    let need = decide_whats_new(&settings.last_run_version, settings.welcome_done, current);
    if need == WhatsNewNeed::Skip {
        return None;
    }
    settings.last_run_version = current.to_string();
    let warning = settings
        .save(launcher_dir)
        .err()
        .map(|error| describe_save_failure(launcher_dir, &error));
    let painter = Painter::new(session.caps.colors, session.caps.unicode).with_glyphs(&skin.glyphs);
    let page = build_whats_new_page(&need, current, false);
    run_whats_new(session, &page, &skin.colors, &painter);
    warning
}
