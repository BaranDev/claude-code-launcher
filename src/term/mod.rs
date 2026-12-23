pub mod caps;
pub mod clicks;
pub mod codepage;
pub mod input;
pub mod paint;
pub mod session;

pub use caps::{Caps, ColorMode, Source, detect_caps, is_pseudo_console};
pub use paint::{BOLD, Mark, Painter, RESET};
