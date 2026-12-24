use crate::features::tools::list_screen::{ListEnd, ListEntry, ListScreen, Stage, run_list};
use crate::features::tools::text_input::draw_wait;
use crate::skin::Colors;
use crate::term::Painter;
use crate::term::session::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAnswer {
    Background,
    Stop,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseQuestion {
    OwnChats,
    BackgroundChat,
}

pub fn build_close_screen<'a>(
    question: CloseQuestion,
    title: &'a str,
    lines: &[String],
) -> ListScreen<'a> {
    let (keep, keep_note) = match question {
        CloseQuestion::OwnChats => ("Keep working", "in the background, come back any time"),
        CloseQuestion::BackgroundChat => ("Leave it running", "only the tab closes"),
    };
    ListScreen {
        close_label: "stay here",
        keys: vec![('b', "keep working"), ('s', "stop")],
        has_keys_on_bar: false,
        ..ListScreen::new(
            title,
            lines.to_vec(),
            vec![
                ListEntry::new(keep, keep_note),
                ListEntry::new("Stop", "nothing is lost, you can open it again"),
                ListEntry::new("Stay here", "nothing changes"),
            ],
        )
    }
}

pub fn read_close_answer(end: ListEnd) -> CloseAnswer {
    match end {
        ListEnd::Picked(0) | ListEnd::Key('b', _) => CloseAnswer::Background,
        ListEnd::Picked(1) | ListEnd::Key(..) => CloseAnswer::Stop,
        ListEnd::Picked(_) | ListEnd::Closed => CloseAnswer::Cancel,
    }
}

pub fn ask_about_chats(
    session: &mut Session,
    colors: &Colors,
    painter: &Painter,
    question: CloseQuestion,
    (title, lines): (&str, &[String]),
) -> CloseAnswer {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    let screen = build_close_screen(question, title, lines);
    read_close_answer(run_list(&mut stage, &screen, 0))
}

pub fn show_progress(session: &mut Session, colors: &Colors, painter: &Painter, line: String) {
    let mut stage = Stage {
        session,
        colors,
        painter,
        path: String::new(),
    };
    draw_wait(&mut stage, "One moment", line);
}
