use super::host::{TabHost, find_chat_area, read_terminal_size};
use super::panes::{MOST_PANES, has_room_for};

pub fn find_shown(merged: &[u64], selected: Option<u64>) -> Vec<u64> {
    match selected {
        Some(id) if merged.contains(&id) => merged.to_vec(),
        other => other.into_iter().collect(),
    }
}

pub fn order_bar(all: &[u64], merged: &[u64]) -> Vec<Vec<u64>> {
    let first = all.iter().find(|id| merged.contains(id));
    all.iter()
        .filter(|id| !merged.contains(id) || Some(*id) == first)
        .map(|id| match merged.contains(id) {
            true => merged.to_vec(),
            false => vec![*id],
        })
        .collect()
}

pub fn merge_next(
    all: &[u64],
    merged: &[u64],
    selected: u64,
    has_room: &dyn Fn(usize) -> bool,
) -> Vec<u64> {
    let place = all.iter().position(|id| *id == selected).unwrap_or(0);
    let free = all[place..]
        .iter()
        .chain(&all[..place])
        .copied()
        .find(|id| *id != selected && !merged.contains(id));
    let can_grow = merged.len() < MOST_PANES && has_room(merged.len() + 1);
    let is_inside = merged.contains(&selected);
    match (is_inside, free) {
        (true, Some(next)) if can_grow => [merged, &[next]].concat(),
        (true, _) => Vec::new(),
        (false, _) if can_grow && !merged.is_empty() => [merged, &[selected]].concat(),
        (false, Some(next)) if has_room(2) => vec![selected, next],
        (false, _) => merged.to_vec(),
    }
}

impl TabHost {
    fn list_ids(&self) -> Vec<u64> {
        self.tabs.iter().map(|tab| tab.id).collect()
    }

    pub fn list_bar_order(&self) -> Vec<Vec<u64>> {
        order_bar(&self.list_ids(), &self.merged)
    }

    pub fn toggle_split(&mut self) {
        let Some(selected) = self.selected else {
            return;
        };
        let area = find_chat_area(read_terminal_size());
        let has_room = |count| has_room_for(count, area);
        self.merged = merge_next(&self.list_ids(), &self.merged, selected, &has_room);
    }

    pub fn focus_next_pane(&mut self) {
        let place = self.merged.iter().position(|id| Some(*id) == self.selected);
        let Some(index) = place else {
            return;
        };
        self.selected = Some(self.merged[(index + 1) % self.merged.len()]);
    }

    pub fn leave_split(&mut self, id: u64) -> Option<u64> {
        let was_inside = self.merged.contains(&id);
        self.merged.retain(|member| *member != id);
        let partner = self.merged.first().copied().filter(|_| was_inside);
        if self.merged.len() < 2 {
            self.merged.clear();
        }
        partner
    }
}
