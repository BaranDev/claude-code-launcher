# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml)

A retro sunset launcher for [Claude Code](https://docs.anthropic.com/en/docs/claude-code). Open your terminal, watch the sun rise over a neon grid, then jump back into any recent chat in its own folder, or start a new one.

![Launcher intro](assets/demo.gif)

## Features

- Animated intro: a rising sun, a chrome title, a scrolling grid and shooting stars. Any key or click moves on.
- Your 50 most recent Claude Code chats, searchable by name or by the prompts you typed, with title, age and folder.
- A details pane for each chat: folder, git branch, model, prompt count, transcript size and the last prompts you typed.
- Enter or double-click resumes the chat in its own folder. Type a folder path instead to start a new chat there.
- Skins: change colors, the logo and the whole scene with a small `skin.toml` and PNG pictures.
- A status menu (F1) that shows what your terminal supports, and a settings panel (Ctrl+O) with on/off switches and the skin list.
- A waiting mark on the terminal tab: a red ring on the tab icon and a `!` in the title while Claude waits for you (see Tab status).
- Runs on Windows (Windows Terminal), Linux and macOS.
- Reads your local `~/.claude` history only. Nothing leaves your machine.

Written in Rust: one small binary (under 2 MB) with no runtime to install. It starts in a few milliseconds and idles under 10 MB of memory.

## Requirements

- Claude Code, with `claude` on your PATH
- Nothing else to run it. Building from source needs [Rust](https://rustup.rs).
- Best in a truecolor, Unicode terminal such as Windows Terminal, kitty, WezTerm, iTerm2, GNOME Terminal or the VS Code terminal. Other terminals get a fallback: colors drop to 256 or 16, and without a UTF-8 locale every glyph is plain ASCII.

## Install

The installers download the latest release binary into `bin/` and set up your shell. If the download fails, or you pass `-FromSource` / `--from-source`, they build it with `cargo build --release` instead.

### Windows

```powershell
git clone https://github.com/BaranDev/claude-code-launcher
cd claude-code-launcher
.\install.ps1 -Name "YourName"
```

Add `-FromSource` to build it yourself. The installer adds a **Claude** profile and color scheme to Windows Terminal (as a settings fragment, so your `settings.json` is not touched). Restart Windows Terminal and pick **Claude** from the tab dropdown.

For the matching tab bar, add this theme to your Windows Terminal `settings.json` and set `"theme": "Claude"`:

```json
{
  "name": "Claude",
  "window": { "applicationTheme": "dark", "useMica": false },
  "tabRow": { "background": "#120E1EFF", "unfocusedBackground": "#120E1EFF" },
  "tab": { "background": "terminalBackground", "unfocusedBackground": "#1A1528FF", "showCloseButton": "hover" }
}
```

### Linux and macOS

```bash
git clone https://github.com/BaranDev/claude-code-launcher
cd claude-code-launcher
./install.sh
```

Add `--from-source` to build it yourself. The installer adds one `source` line to your `~/.bashrc` or `~/.zshrc`. Open a new terminal and run `claude-launcher`. To use it as your terminal's start command, set the profile command to `bash -ic 'claude-launcher; exec bash'`.

Release binaries exist for Windows x64, Linux x64 (static), macOS arm64 and macOS x64.

## Controls

| Key | Action |
| --- | --- |
| Any key or click | Skip the intro |
| Up, Down, mouse wheel | Move through chats |
| Typing | Search chats |
| `@` | Open a list of search scopes (`@name`, `@prompt`, `@folder`). Up and Down choose, Tab or Enter inserts the token, Esc closes only the list, a click on a row inserts it |
| Enter or double-click | Resume the selected chat in its folder |
| Ctrl+R | Rename the highlighted chat. The search bar becomes a rename field with the current title; Enter saves, Esc cancels. It saves the name the way Claude Code's own `/rename` does, so `claude --resume` and Claude Code show it too. Does nothing in the folders view |
| Ctrl+N | Open the folders view to start a new chat. The folder of the highlighted chat is preselected. Ctrl+N or Esc goes back to the chat list |
| Enter or double-click in the folders view | Start a new chat in that folder |
| Tab in the folders view | Open the highlighted folder, so its subfolders are listed |
| Folder path + Enter | Start a new chat in that folder (still works from the chat list when no chat matches) |
| Folder path that does not exist + Enter | The message row asks `create <path> and start a chat there?`. Enter creates the folder (parents too) and starts the chat there; Esc or any other key cancels and creates nothing. Plain words never trigger it, only text that looks like a path (`~/code/new`, `D:\work\new`, `./app`, quotes allowed). If a file is in the way or the folder cannot be created, the message row says why |
| F1 | Open the status menu: what your terminal supports, the version and the file paths. Read-only. Esc closes it |
| Ctrl+O | Open the settings panel. Up/Down move, Enter, Space, Left or Right flip a switch (saved at once), Enter on a skin makes it active. Esc or Ctrl+O closes it |
| Ctrl+A | Turn the intro and outro animations off or on. On by default; the choice is kept in `~/.claude/launcher/settings.toml` |
| Esc or Ctrl+C | Back to the shell |

### Search

The search bar starts with `@name ` already typed. Put a scope token anywhere in the bar to choose what is searched:

| Token | Searches |
| --- | --- |
| `@name` | Chat titles and folder names, fuzzy |
| `@prompt` | Every prompt of each chat. Each word you type must appear in one prompt, in any order |
| `@folder` | Folders instead of chats, to start a new chat. `@name` and `@prompt` are ignored while it is in the bar |

Type `@` and a list of the available scopes opens under the bar; keep typing to filter it. Tokens already in the bar are not offered again. Use both tokens to search both. With no token, names are searched. A line under the bar shows what is active, for example `name search enabled · prompt search enabled`. Name matches come first, then prompt-only matches, and the details pane shows the prompt that matched.

### New chat

Press Ctrl+N (or type `@folder`) to list the folders of your recent chats, newest first, with how many chats each has. Type to filter them. Type a path (`~/code`, `D:\work`, `./app`, quotes allowed) and the list shows that folder and its subfolders from disk instead. Tab opens the highlighted folder so you can walk down the tree, Enter starts a new chat in the highlighted folder, and Esc goes back to the chat list. The details pane shows the folder, how many chats it has, when it was last used and its latest chat titles. With no chats at all the launcher opens in this view.

### Skins

A skin changes the colors, the logo, the greeting texts and the animated scene. The default skin is called synthwave and is built into the binary. Make your own with:

```bash
claude-launcher skin new my-skin
claude-launcher skin check my-skin
```

Then pick it in the settings panel (Ctrl+O). See [SKINS.md](SKINS.md) for a walk-through and the limits.

### Tab status

For chats started from the launcher, the tab shows what Claude is doing:

| State | Ring | Title |
| --- | --- | --- |
| working | spinning | `<chat name>` |
| your turn | red | `! <chat name>` |
| needs approval | red | `! approve <tool> · <chat name>` |
| asking a question | red | `! question · <chat name>` |
| turn failed | red | `! error · <chat name>` |

The launcher writes `~/.claude/launcher/tab-hooks.json` on every run and the wrapper starts `claude --settings` with it, so your own `settings.json` is never touched and your own hooks keep working. The wrapper also sets `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1` for that one `claude` process, so Claude Code does not overwrite the title, and it clears the ring and the title when `claude` exits. The chat name is the title from Ctrl+R or `/rename`, else the start of your first prompt, else the folder name. It is on by default; turn it off with the Tab status switch in the settings panel (Ctrl+O), which removes the file. The hook is the launcher binary itself (`claude-launcher hook`), a few milliseconds per call, and it never fails a Claude session. The launcher skips the file, and F1 says why, when its own path contains a quote, backtick, dollar sign or backslash.

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CLAUDE_LAUNCHER_NAME` | your login name | The name in the greeting |
| `CLAUDE_LAUNCHER_COLORS` | detected | `truecolor`, `256` or `16`. Set it when the detection guesses wrong |
| `CLAUDE_LAUNCHER_ASCII` | detected | `1` for plain ASCII glyphs, `0` to force Unicode |
| `CLAUDE_LAUNCHER_SKIN` | the skin saved in the settings panel (Ctrl+O) | Use this skin for one run, and on every launch while it is set (it wins over the settings panel choice) |

Settings are saved in `~/.claude/launcher/settings.toml`, your skins live in `~/.claude/launcher/skins/` and converted pictures are cached in `~/.claude/launcher/cache/`. An old `~/.claude/launcher-animations-off` file is migrated into the settings on the first run.

## How it works

The `claude-launcher` binary draws the intro, reads `~/.claude/history.jsonl` and the chat transcripts, and runs the picker. It prints your pick on stdout, and a small wrapper (`claude-launcher.ps1` on Windows, the `claude-launcher` shell function on Linux and macOS) changes into the folder and starts `claude`, so you stay in that folder after Claude Code exits.

## Building from source

```bash
cargo build --release
cargo test
```

The picture generators are Rust examples:

```bash
cargo run --release --example make_assets   # terminal background and profile icon
cargo run --release --example render_demo   # assets/demo.gif
```

`cargo test --release --test budgets -- --ignored --nocapture` measures start time, memory, frame time, binary size and search time against the budgets.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). Made by [Barandev](https://github.com/BaranDev).

The pixel GitHub mark comes from GitHub's own favicon. GitHub and the GitHub logo are trademarks of GitHub, Inc.
