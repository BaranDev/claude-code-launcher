pub mod apply_skin;
mod aside;
pub mod ccl;
pub mod ccl_npm;
pub mod ccl_startup;
pub mod claude_folder;
pub mod claude_settings;
pub mod env;
pub mod leftovers;
pub mod path_env;
pub mod profile;
#[cfg(windows)]
mod registry;
pub mod uninstall;
pub mod update;

#[cfg(test)]
mod apply_skin_tests;
#[cfg(test)]
mod aside_tests;
#[cfg(test)]
mod ccl_npm_tests;
#[cfg(test)]
mod ccl_tests;
#[cfg(test)]
mod path_env_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod uninstall_tests;
#[cfg(test)]
mod update_tests;
