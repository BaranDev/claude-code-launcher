import argparse
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import pyte

IS_WINDOWS = os.name == "nt"
if IS_WINDOWS:
    from winpty import PtyProcess
else:
    from ptyprocess import PtyProcessUnicode as PtyProcess

HOME = Path.home()
CLAUDE = HOME / ".claude"
SCREENS = Path("screens").resolve()
WELCOME = "Welcome to Claude Launcher"
ENTER, ESC = "\r", "\x1b"
ANSWERS = [
    ("press any key", "x"),
    ("You are not logged in", ENTER),
    (WELCOME, ENTER),
    ("works better", ESC),
    ("Introducing Agent manager mode", ESC),
    ("Keep your chats", ENTER),
]
UPDATE_ANSWERS = ["is the newest version", "always runs the newest version", "is out, you have"]
problems = []


def pack(entry):
    return json.dumps(entry, separators=(",", ":")) + "\n"


def write_chat(index, title):
    session = f"{index}1111111-2222-3333-4444-555555555555"
    project = HOME / f"first-start-{index}"
    project.mkdir(exist_ok=True)
    folder = CLAUDE / "projects" / project.name
    folder.mkdir(parents=True, exist_ok=True)
    message = {
        "type": "user",
        "uuid": f"{index}2222222-2222-3333-4444-555555555555",
        "sessionId": session,
        "cwd": str(project),
        "timestamp": "2026-12-27T10:00:00.000Z",
        "message": {"role": "user", "content": "fix the login bug"},
    }
    name = {"type": "custom-title", "customTitle": title, "sessionId": session}
    (folder / f"{session}.jsonl").write_text(pack(message) + pack(name), encoding="utf-8")
    sent_at = int(time.time() * 1000) - 60_000 * (index + 1)
    return pack({"display": "fix the login bug", "project": str(project), "timestamp": sent_at, "sessionId": session})


def write_chats():
    lines = [write_chat(index, title) for index, title in enumerate(["Demo Chat", "Older Chat"])]
    (CLAUDE / "history.jsonl").write_text("".join(lines), encoding="utf-8")


def check(is_fine, words):
    print(f"{'ok ' if is_fine else 'BAD'} {words}", flush=True)
    if not is_fine:
        problems.append(words)


class Terminal:
    def __init__(self, name, command):
        self.name = name
        self.screen = pyte.Screen(140, 40)
        self.stream = pyte.Stream(self.screen)
        words = ["cmd.exe", "/c", *command] if IS_WINDOWS else command
        env = {**os.environ, "TERM": "xterm-256color", "COLORTERM": "truecolor"}
        if not IS_WINDOWS:
            env["LANG"] = "en_US.UTF-8" if sys.platform == "darwin" else "C.UTF-8"
        self.process = PtyProcess.spawn(words, dimensions=(40, 140), env=env, cwd=str(HOME))
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        while True:
            try:
                self.stream.feed(self.process.read(4096))
            except (EOFError, OSError):
                return

    def read_text(self):
        return "\n".join(line.rstrip() for line in self.screen.display)

    def save(self, label):
        text = f"{label}\n{self.read_text()}\n"
        count = len(list(SCREENS.glob(f"{self.name}-*")))
        (SCREENS / f"{self.name}-{count:02d}.txt").write_text(text, encoding="utf-8")
        print(f"\n--- {self.name}, {text}", flush=True)

    def stop_with(self, words):
        self.save(words)
        raise SystemExit(f"{self.name}: {words}")


def find_answer(text):
    return next((answer for answer in ANSWERS if answer[0] in text), None)


def answer_question(terminal, question, keys, asked):
    if asked.count(question) == 3:
        terminal.stop_with(f"the answer to {question!r} does nothing")
    time.sleep(1.5)
    terminal.save(f"answering {question!r}")
    terminal.process.write(keys)
    asked.append(question)
    time.sleep(2)


def is_home(terminal):
    text = terminal.read_text()
    return "Demo Chat" in text and "Older Chat" in text and not find_answer(text)


def reach_home(terminal):
    asked = []
    deadline = time.time() + 90
    while time.time() < deadline:
        time.sleep(0.5)
        if not terminal.process.isalive():
            terminal.stop_with("closed before Home was there")
        answer = find_answer(terminal.read_text())
        if answer:
            answer_question(terminal, *answer, asked)
            continue
        if not is_home(terminal):
            continue
        time.sleep(4)
        if is_home(terminal):
            terminal.save("Home")
            return asked
    terminal.stop_with("Home did not show up")


def wait_until_closed(terminal, seconds):
    deadline = time.time() + seconds
    while terminal.process.isalive() and time.time() < deadline:
        time.sleep(0.3)
    return not terminal.process.isalive()


def leave(terminal):
    for _ in range(4):
        terminal.process.write(ESC)
        if wait_until_closed(terminal, 8):
            check(not terminal.process.exitstatus, f"{terminal.name} closes without an error")
            return
    terminal.stop_with("does not close with Esc")


def run(words, answer=None):
    done = subprocess.run(
        words, shell=IS_WINDOWS, input=answer, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60
    )
    print(f"\n$ {' '.join(words)}\n{done.stdout}{done.stderr}exit {done.returncode}", flush=True)
    return done.stdout + done.stderr


def find_ccl():
    own = Path(os.environ["LOCALAPPDATA"], "Programs", "claude-launcher") if IS_WINDOWS else HOME / ".local" / "bin"
    return shutil.which("ccl", path=os.pathsep.join([os.environ["PATH"], str(own)]))


def check_update(command):
    text = run([*command, "update"])
    if "error: 403" in text:
        print("--  GitHub limits this shared computer, update not checked")
        return
    check(any(answer in text for answer in UPDATE_ANSWERS), "update knows the newest version")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command")
    parser.add_argument("--version", default="")
    options = parser.parse_args()
    command = options.command.split()
    SCREENS.mkdir(exist_ok=True)
    check(f"claude-launcher {options.version}" in run([*command, "--version"]), "the version is right")
    write_chats()
    first = Terminal("first start", command)
    check(WELCOME in reach_home(first), "the first start shows the welcome screen, then the chats")
    leave(first)
    ccl = find_ccl()
    check(ccl and "claude-launcher " in run([ccl, "--version"]), f"ccl works after the first start, {ccl}")
    check("Demo Chat" in run([*command, "search", "login"]), "search finds the chat")
    second = Terminal("second start", command)
    check(WELCOME not in reach_home(second), "the second start goes straight to the chats")
    leave(second)
    check_update(command)
    run([*command, "uninstall"], "y\n")
    time.sleep(6)
    check(not (CLAUDE / "launcher").exists(), "uninstall leaves no launcher folder")
    check((CLAUDE / "projects" / "first-start-0").exists(), "the chats stay")
    if problems:
        raise SystemExit(f"{len(problems)} problems")


main()
