use super::bar::BarTab;
use super::host::TabHost;
use super::report::describe_state;
use crate::features::tab_status::hook::TabState;
use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::term::session::Session;

fn describe_tab(tab: &BarTab) -> &'static str {
    match tab.state {
        _ if tab.has_ended => "ended",
        TabState::YourTurn if !tab.is_seen => "done",
        _ => describe_state(&tab.state),
    }
}

pub fn build_open_list(tabs: &[BarTab]) -> ListScreen<'static> {
    let entries = tabs
        .iter()
        .map(|tab| ListEntry::new(format!("{} {}", tab.number, tab.name), describe_tab(tab)));
    ListScreen {
        enter_label: "open",
        ..ListScreen::new("Open chats", Vec::new(), entries.collect())
    }
}

impl TabHost {
    pub fn pick_from_list(&mut self, session: &mut Session) -> bool {
        let mut tabs = self.view_bar(false, "", "").tabs.concat();
        tabs.sort_by_key(|tab| tab.number);
        let selected = tabs.iter().position(|tab| Some(tab.id) == self.selected);
        let mut stage = Stage {
            session,
            colors: &self.colors,
            painter: &self.painter,
            path: String::new(),
        };
        let end = run_list(&mut stage, &build_open_list(&tabs), selected.unwrap_or(0));
        let ListEnd::Picked(index) = end else {
            return false;
        };
        self.select(tabs[index].id);
        true
    }
}
