use super::switch_rows::step_page_size;
use crate::features::settings_panel::setup_rows::Direction;

#[test]
fn page_size_steps_forward_and_wraps() {
    assert_eq!(step_page_size(50, Direction::Forward), 75);
    assert_eq!(step_page_size(175, Direction::Forward), 200);
    assert_eq!(step_page_size(200, Direction::Forward), 50);
}

#[test]
fn page_size_steps_backward_and_wraps() {
    assert_eq!(step_page_size(75, Direction::Backward), 50);
    assert_eq!(step_page_size(50, Direction::Backward), 200);
}

#[test]
fn unknown_page_size_steps_from_the_first_entry() {
    assert_eq!(step_page_size(60, Direction::Forward), 75);
}
