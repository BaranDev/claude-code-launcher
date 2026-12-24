use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossterm::event::{self, Event, KeyEvent, KeyEventKind, MouseButton, MouseEventKind};

use super::clicks::find_key_at;

pub const BAR_ROW: u16 = u16::MAX;
static HAS_BAR: AtomicBool = AtomicBool::new(false);
static NEXT_KEY: Mutex<Option<KeyEvent>> = Mutex::new(None);

pub fn reserve_bar_row(is_reserved: bool) {
    HAS_BAR.store(is_reserved, Ordering::SeqCst);
}

pub fn count_bar_rows() -> u16 {
    u16::from(HAS_BAR.load(Ordering::SeqCst))
}

fn move_below_bar(row: u16, bar_rows: u16) -> u16 {
    row.checked_sub(bar_rows).unwrap_or(BAR_ROW)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Key(KeyEvent),
    Click { col: u16, row: u16 },
    Wheel(i8),
    Resize(u16, u16),
}

pub fn map_event(event: Event) -> Option<Input> {
    match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => Some(Input::Key(key)),
        Event::Mouse(mouse) => map_mouse(mouse.kind, mouse.column, mouse.row),
        Event::Resize(cols, rows) => Some(Input::Resize(cols, rows)),
        _ => None,
    }
}

fn map_mouse(kind: MouseEventKind, col: u16, row: u16) -> Option<Input> {
    match kind {
        MouseEventKind::Down(MouseButton::Left) => Some(Input::Click {
            col,
            row: move_below_bar(row, count_bar_rows()),
        }),
        MouseEventKind::ScrollUp => Some(Input::Wheel(-1)),
        MouseEventKind::ScrollDown => Some(Input::Wheel(1)),
        _ => None,
    }
}

pub fn press_next(key: KeyEvent) {
    if let Ok(mut next) = NEXT_KEY.lock() {
        *next = Some(key);
    }
}

fn take_next_key() -> Option<KeyEvent> {
    NEXT_KEY.lock().ok()?.take()
}

fn press_clicked_key(input: Input) -> Input {
    let Input::Click { col, row } = input else {
        return input;
    };
    find_key_at(col, row).map_or(input, Input::Key)
}

pub fn poll_input(timeout: Duration) -> Option<Input> {
    if let Some(key) = take_next_key() {
        return Some(Input::Key(key));
    }
    if !event::poll(timeout).ok()? {
        return None;
    }
    map_event(event::read().ok()?).map(press_clicked_key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEventState, KeyModifiers, MouseEvent};

    fn mouse(kind: MouseEventKind) -> Event {
        Event::Mouse(MouseEvent {
            kind,
            column: 7,
            row: 3,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers,
            kind,
            state: KeyEventState::NONE,
        })
    }

    #[test]
    fn maps_mouse_and_keys() {
        assert_eq!(
            map_event(mouse(MouseEventKind::Down(MouseButton::Left))),
            Some(Input::Click { col: 7, row: 3 })
        );
        assert_eq!(
            map_event(mouse(MouseEventKind::Down(MouseButton::Right))),
            None
        );
        assert_eq!(
            map_event(mouse(MouseEventKind::Up(MouseButton::Left))),
            None
        );
        assert_eq!(
            map_event(mouse(MouseEventKind::ScrollDown)),
            Some(Input::Wheel(1))
        );
        assert_eq!(
            map_event(mouse(MouseEventKind::ScrollUp)),
            Some(Input::Wheel(-1))
        );
        assert_eq!(
            map_event(Event::Resize(80, 24)),
            Some(Input::Resize(80, 24))
        );
        assert_eq!(map_event(Event::FocusGained), None);
    }

    #[test]
    fn keeps_only_key_presses() {
        let press = key(KeyCode::Char('a'), KeyModifiers::NONE, KeyEventKind::Press);
        assert!(matches!(map_event(press), Some(Input::Key(_))));
        let release = key(
            KeyCode::Char('a'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        assert_eq!(map_event(release), None);
        let repeat = key(KeyCode::Char('a'), KeyModifiers::NONE, KeyEventKind::Repeat);
        assert_eq!(map_event(repeat), None);
    }

    #[test]
    fn passes_ctrl_c_through_as_a_key() {
        let ctrl_c = key(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        let Some(Input::Key(found)) = map_event(ctrl_c) else {
            panic!("ctrl+c must map to a key");
        };
        assert_eq!(found.code, KeyCode::Char('c'));
        assert_eq!(found.modifiers, KeyModifiers::CONTROL);
    }
}
