use std::path::Path;

use crate::settings::Settings;
use crate::setup::ccl::drop_unwanted_ccl;
use crate::setup::env::SetupEnv;

pub fn drop_unwanted_ccl_quietly(settings: &Settings, launcher_dir: &Path) {
    let env = SetupEnv::detect(launcher_dir);
    let install_dir = env.find_install_dir();
    let _ = drop_unwanted_ccl(
        settings.ccl_wanted,
        &install_dir,
        &env.search_path,
        env.is_windows,
    );
}
