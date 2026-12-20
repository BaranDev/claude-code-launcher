use std::path::PathBuf;

use super::leave_prompt::LeaveTarget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Sections,
    Fields,
    Footer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorState {
    pub section: usize,
    pub field: usize,
    pub pane: Pane,
    pub input: Option<String>,
    pub import_path: Option<String>,
    pub is_preview_open: bool,
    pub message: Option<String>,
    pub open_layer: Option<usize>,
    pub new_layer_type: Option<usize>,
    pub leave_prompt: Option<LeaveTarget>,
    pub pending_exit: Option<LeaveTarget>,
    pub cache_dir: PathBuf,
    pub columns: usize,
}

impl EditorState {
    pub fn new(cache_dir: PathBuf) -> EditorState {
        EditorState {
            section: 0,
            field: 0,
            pane: Pane::Sections,
            input: None,
            import_path: None,
            is_preview_open: false,
            message: None,
            open_layer: None,
            new_layer_type: None,
            leave_prompt: None,
            pending_exit: None,
            cache_dir,
            columns: 200,
        }
    }

    pub fn is_preview_only(&self) -> bool {
        self.is_preview_open && self.columns < 120
    }

    pub fn is_typing(&self) -> bool {
        self.input.is_some() || self.import_path.is_some() || self.new_layer_type.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorStep {
    Stay,
    Redraw,
    Save,
    Close,
    AskClaude,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorExit {
    Saved(String),
    SavedAskClaude(String),
    Closed,
    AskClaude,
}
