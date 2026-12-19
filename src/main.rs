use claude_launcher::app;
use claude_launcher::cli::{Command, parse_args, run_command};
use claude_launcher::launch::start_picked_chat;
use claude_launcher::term::codepage::Utf8Console;

fn run_launcher() -> i32 {
    let _console = Utf8Console::enter();
    start_picked_chat(app::run())
}

fn main() {
    claude_launcher::term::session::start_clock();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Command::Launch => std::process::exit(run_launcher()),
        command => std::process::exit(run_command(command)),
    }
}
