use claude_launcher::app;
use claude_launcher::cli::{Command, parse_args, run_command};
use claude_launcher::launch::start_picked_chat;

fn main() {
    claude_launcher::term::session::start_clock();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Command::Launch => std::process::exit(start_picked_chat(app::run())),
        command => std::process::exit(run_command(command)),
    }
}
