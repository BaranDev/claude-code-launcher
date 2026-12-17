"""End-to-end smoke test on Linux: drives the launcher in a real pty with a fake
Claude history, a stub claude command and a downloaded fzf."""
import fcntl
import json
import os
import pty
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FZF_VERSION = os.environ.get("FZF_VERSION", "0.76.0")
SID = "11111111-2222-3333-4444-555555555555"
T = tempfile.mkdtemp(prefix="claude-launcher-test-")


def setup():
    for d in ("bin", "proj", "home/.claude/projects/proj"):
        os.makedirs(os.path.join(T, d))
    url = "https://github.com/junegunn/fzf/releases/download/v%s/fzf-%s-linux_amd64.tar.gz" % (FZF_VERSION, FZF_VERSION)
    subprocess.run("curl -fsSL %s | tar xz -C %s/bin" % (url, T), shell=True, check=True)
    with open(T + "/bin/claude", "w") as f:
        f.write('#!/bin/sh\necho "args=$* pwd=$(pwd)" > %s/result\n' % T)
    os.chmod(T + "/bin/claude", 0o755)
    now = int(time.time() * 1000)
    with open(T + "/home/.claude/history.jsonl", "w") as f:
        for i, prompt in enumerate(["fix the login bug", "add tests for it"]):
            entry = {"display": prompt, "project": T + "/proj", "timestamp": now - 60000 + i, "sessionId": SID}
            f.write(json.dumps(entry, separators=(",", ":")) + "\n")
    with open(T + "/home/.claude/projects/proj/%s.jsonl" % SID, "w") as f:
        f.write(json.dumps({"customTitle": "Demo Chat", "gitBranch": "main"}, separators=(",", ":")) + "\n")


def run(steps, **extra):
    if os.path.exists(T + "/result"):
        os.remove(T + "/result")
    pid, fd = pty.fork()
    if pid == 0:
        env = dict(os.environ, HOME=T + "/home", PATH=":".join([T + "/bin", os.path.dirname(sys.executable), "/usr/bin", "/bin"]),
                   **{"TERM": "xterm-256color", "LANG": "C.UTF-8", "COLORTERM": "truecolor", "CLAUDE_LAUNCHER_NAME": "Tester", **extra})
        os.chdir(T)
        script = 'source "%s/claude-launcher.sh"; claude-launcher; echo "SHELL_PWD=$(pwd)"' % REPO
        os.execvpe("bash", ["bash", "-c", script], env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 150, 0, 0))
    out = b""

    def pump(seconds):
        nonlocal out
        end = time.time() + seconds
        while time.time() < end:
            if select.select([fd], [], [], 0.05)[0]:
                try:
                    out += os.read(fd, 65536)
                except OSError:
                    return

    for wait, data in steps:
        pump(wait)
        os.write(fd, data)
    pump(3)
    os.waitpid(pid, 0)
    result = open(T + "/result").read().strip() if os.path.exists(T + "/result") else None
    return out.decode("utf-8", "replace"), result


def main():
    setup()
    checks = []
    text, result = run([(3, b"x"), (2, b"\r")])
    checks += [
        ("intro drawn", "press any key" in text),
        ("greeting uses CLAUDE_LAUNCHER_NAME", "Tester" in text),
        ("chat list shown", "RECENT CHATS" in text),
        ("details pane rendered", "◢" in text),
        ("enter resumes in the chat folder", result == "args=--resume %s pwd=%s/proj" % (SID, T)),
        ("shell stays in the chat folder", "SHELL_PWD=%s/proj" % T in text),
    ]
    text, result = run([(3, b"\x1b[<0;10;10M\x1b[<0;10;10m"), (2, b"/tmp"), (0.6, b"\r")])
    checks.append(("click skips intro, typed folder starts a new chat", result == "args= pwd=/tmp"))
    text, result = run([(3, b"x"), (2, b"\x1b")])
    checks.append(("esc leaves without starting claude", result is None and "SHELL_PWD=%s" % T in text))
    text, result = run([(3, b"x"), (2, b"\r")], TERM="linux", LANG="C", COLORTERM="", WT_SESSION="", TERM_PROGRAM="")
    checks.append(("plain terminal gets 16 colors and ASCII, still resumes",
                   "\x1b[38;2;" not in text and "\u2580" not in text and "RECENT CHATS" in text and result is not None))
    text, result = run([(3, b"x"), (2, b"\x01"), (1.5, b"\r")])
    checks.append(("ctrl-a turns animations off", "animations off" in text and result is not None))
    text, result = run([(2, b"\r")])
    checks.append(("animations off skips intro and outro", "press any key" not in text and "resuming" not in text and result is not None))
    for name, ok in checks:
        print("%s  %s" % ("PASS" if ok else "FAIL", name))
    return 0 if all(ok for _, ok in checks) else 1


if __name__ == "__main__":
    sys.exit(main())
