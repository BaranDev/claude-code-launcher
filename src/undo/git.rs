use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub(super) enum GitError {
    TimedOut,
    Failed(String),
}

impl GitError {
    pub(super) fn describe(&self) -> String {
        match self {
            GitError::TimedOut => "Saving the folder took too long. Try again.".to_string(),
            GitError::Failed(reason) => format!("Git could not finish. {reason}"),
        }
    }
}

impl From<io::Error> for GitError {
    fn from(error: io::Error) -> GitError {
        GitError::Failed(error.to_string())
    }
}

pub(super) struct Git {
    pub(super) git_dir: PathBuf,
    pub(super) work_tree: Option<PathBuf>,
    pub(super) index_file: Option<PathBuf>,
    pub(super) deadline: Instant,
}

pub fn is_git_installed() -> bool {
    build_bare_command()
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn build_bare_command() -> Command {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(name);
        }
    }
    command.stdin(Stdio::null());
    hide_window(&mut command);
    command
}

#[cfg(windows)]
pub(super) fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(unix)]
pub(super) fn hide_window(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
fn kill_process_tree(child: &mut Child) {
    let mut command = Command::new("taskkill");
    command
        .args(["/T", "/F", "/PID", &child.id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    let _ = command.status();
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(unix)]
fn kill_process_tree(child: &mut Child) {
    unsafe {
        libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
    }
    let _ = child.wait();
}

fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

fn wait_until(child: &mut Child, deadline: Instant) -> Result<ExitStatus, GitError> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            kill_process_tree(child);
            return Err(GitError::TimedOut);
        }
        thread::sleep(Duration::from_millis(3));
    }
}

impl Git {
    pub(super) fn run(&self, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, GitError> {
        self.check_time_left()?;
        let mut child = self.build_command(args).spawn()?;
        let stdin = child.stdin.take();
        thread::spawn(move || {
            if let Some(mut stdin) = stdin {
                let _ = stdin.write_all(&input);
            }
        });
        let output = read_in_background(child.stdout.take());
        let errors = read_in_background(child.stderr.take());
        let status = wait_until(&mut child, self.deadline)?;
        let output = output.join().unwrap_or_default();
        if status.success() {
            return Ok(output);
        }
        let errors = errors.join().unwrap_or_default();
        let reason = String::from_utf8_lossy(&errors);
        Err(GitError::Failed(
            reason.lines().last().unwrap_or_default().to_string(),
        ))
    }

    pub(super) fn check_time_left(&self) -> Result<(), GitError> {
        match Instant::now() < self.deadline {
            true => Ok(()),
            false => Err(GitError::TimedOut),
        }
    }

    pub(super) fn read_line(&self, args: &[&str]) -> Result<String, GitError> {
        let output = self.run(args, Vec::new())?;
        Ok(String::from_utf8_lossy(&output).trim().to_string())
    }

    pub(super) fn read_paths(&self, args: &[&str]) -> Result<Vec<String>, GitError> {
        Ok(split_paths(&self.run(args, Vec::new())?))
    }

    fn build_command(&self, args: &[&str]) -> Command {
        let mut command = build_bare_command();
        let hooks = self.git_dir.join("no-hooks");
        for setting in [
            "core.autocrlf=false",
            "core.safecrlf=false",
            "core.longpaths=true",
            "core.bare=false",
            "core.fsmonitor=false",
            "core.logAllRefUpdates=false",
            "gc.auto=0",
            "gc.autoDetach=false",
            "commit.gpgsign=false",
            "user.name=Snapshots",
            "user.email=snapshots@localhost",
        ] {
            command.args(["-c", setting]);
        }
        command
            .arg("-c")
            .arg(join_argument("core.hooksPath=", &hooks))
            .arg(join_argument("--git-dir=", &self.git_dir));
        command.current_dir(&self.git_dir);
        if let Some(work_tree) = &self.work_tree {
            command
                .arg(join_argument("--work-tree=", work_tree))
                .current_dir(work_tree);
        }
        if let Some(index_file) = &self.index_file {
            command.env("GIT_INDEX_FILE", index_file);
        }
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }
}

fn join_argument(prefix: &str, path: &Path) -> std::ffi::OsString {
    let mut argument = std::ffi::OsString::from(prefix);
    argument.push(path);
    argument
}

fn split_paths(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .filter_map(|part| String::from_utf8(part.to_vec()).ok())
        .collect()
}

pub(super) fn join_paths<'a>(paths: impl IntoIterator<Item = &'a String>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for path in paths {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
    }
    bytes
}
