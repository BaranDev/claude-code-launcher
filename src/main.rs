use claude_launcher::app;
use claude_launcher::cli::{Command, parse_args, run_command};
use claude_launcher::features::chat_wrap::session::write_emergency_restore;
use claude_launcher::launch::{LaunchEnd, start_picked_chat};
use claude_launcher::term::codepage::Utf8Console;
use claude_launcher::term::session::install_panic_hook;
use claude_launcher::updates::apply::{UpdateEnd, apply_update, describe_update_failure};
use claude_launcher::updates::offer::{check_again_after_chat, start_for_this_run};

fn run_launcher() -> i32 {
    let _console = Utf8Console::enter();
    let mut should_play_intro = true;
    let mut updates = start_for_this_run();
    loop {
        match start_picked_chat(app::run(should_play_intro, &mut updates)) {
            LaunchEnd::Left => return 0,
            LaunchEnd::Quit => return 10,
            LaunchEnd::Failed(code) => return code,
            LaunchEnd::Update(latest) => match apply_update(updates.kind, &latest) {
                UpdateEnd::HandedOff => return 11,
                UpdateEnd::Restarted(code) => return code,
                UpdateEnd::Failed(reason) => {
                    updates.failure =
                        Some(describe_update_failure(&reason, env!("CARGO_PKG_VERSION")));
                    should_play_intro = false;
                }
            },
            LaunchEnd::ProfileChanged => should_play_intro = false,
            LaunchEnd::ClaudeExited => {
                should_play_intro = false;
                check_again_after_chat(&mut updates);
            }
        }
    }
}

fn main() {
    install_panic_hook(write_emergency_restore);
    claude_launcher::term::session::start_clock();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Command::Launch => std::process::exit(run_launcher()),
        command => std::process::exit(run_command(command)),
    }
}
