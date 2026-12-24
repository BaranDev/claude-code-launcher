use super::*;
use crate::skin::builtin_skin;
use crate::term::ColorMode;

fn show(size: (usize, usize), weak: WeakTerminal) -> Vec<String> {
    let painter = Painter::new(ColorMode::TrueColor, true);
    let colors = builtin_skin().colors;
    place_question(size, weak, "Windows Terminal", &colors, &painter).rows
}

#[test]
fn the_box_says_where_you_are_and_where_enter_goes() {
    let text = show((140, 30), WeakTerminal::Editor).join("\n");
    assert!(text.contains("Windows Terminal works better"));
    assert!(text.contains("the terminal of your code editor"));
    assert!(text.contains("open it in Windows Terminal"));
    assert!(text.contains("stay here"));
}

#[test]
fn the_box_fits_every_size_it_is_shown_in() {
    for width in 40..=120 {
        for height in 8..=24 {
            assert!(show((width, height), WeakTerminal::OldConsole).len() <= height);
        }
    }
}

#[test]
fn enter_moves_and_esc_stays() {
    let press = |code| handle_move_key(KeyEvent::new(code, KeyModifiers::NONE));
    assert_eq!(press(KeyCode::Enter), Some(Answer::Move));
    assert_eq!(press(KeyCode::Esc), Some(Answer::Stay));
    assert_eq!(press(KeyCode::Char('q')), None);
    let quit = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert_eq!(handle_move_key(quit), Some(Answer::Stay));
}

#[test]
fn staying_is_remembered() {
    let launcher = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    assert_eq!(remember_stay(&mut settings, launcher.path()), None);
    assert!(Settings::load(launcher.path(), launcher.path()).terminal_tip_done);
}
