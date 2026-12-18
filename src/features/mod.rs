pub mod details;
pub mod intro;
pub mod outro;
pub mod picker;

use crate::term::Caps;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Support {
    Full,
    Fallback(String),
    Unavailable(String),
}

pub trait Feature {
    fn name(&self) -> &'static str;
    fn support(&self, caps: &Caps, size: (usize, usize)) -> Support;
}
