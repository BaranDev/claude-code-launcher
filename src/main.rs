use claude_launcher::app;
use claude_launcher::cli::{Command, parse_args, run_command};
use claude_launcher::features::chat_wrap::session::write_emergency_restore;
use claude_launcher::launch::{LaunchEnd, find_own_exe, start_picked_chat};
use claude_launcher::term::codepage::Utf8Console;
use claude_launcher::term::session::install_panic_hook;
use claude_launcher::updates::apply::{
    UpdateEnd, apply_update, describe_update_failure, start_new_version,
};
use claude_launcher::updates::offer::{UpdateSession, check_again_after_chat, start_for_this_run};

fn note_failure(updates: &mut UpdateSession, reason: &str) {
    updates.failure = Some(describe_update_failure(reason, env!("CARGO_PKG_VERSION")));
}

fn restart(updates: &UpdateSession) -> Result<i32, String> {
    let exe = updates
        .exe
        .as_deref()
        .ok_or("could not find the launcher program")?;
    start_new_version(exe)
}

fn run_launcher() -> i32 {
    let _console = Utf8Console::enter();
    app::open_last_account();
    let mut should_play_intro = !app::is_restarted();
    let mut updates = start_for_this_run();
    loop {
        match start_picked_chat(app::run(should_play_intro, &mut updates)) {
            LaunchEnd::Left => return 0,
            LaunchEnd::Quit => return 10,
            LaunchEnd::Failed(code) => return code,
            LaunchEnd::Update(_) => match apply_update(updates.kind) {
                UpdateEnd::HandedOff => return 11,
                UpdateEnd::Failed(reason) => {
                    note_failure(&mut updates, &reason);
                    should_play_intro = false;
                }
            },
            LaunchEnd::Restart => match restart(&updates) {
                Ok(code) => return code,
                Err(reason) => {
                    note_failure(&mut updates, &reason);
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
    let _ = find_own_exe();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Command::Launch => std::process::exit(run_launcher()),
        command => std::process::exit(run_command(command)),
    }
}
