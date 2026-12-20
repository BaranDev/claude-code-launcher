# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml)

A retro sunset launcher for [Claude Code](https://docs.anthropic.com/en/docs/claude-code). Open your terminal, watch the sun rise over a neon grid, then jump back into any recent chat in its own folder, or start a new one.

![Launcher intro](assets/demo.gif)

## Features

- Animated intro: a rising sun, a chrome title, a scrolling grid and shooting stars. Any key or click moves on.
- Your 50 most recent Claude Code chats, searchable by name or by the prompts you typed, with title, age and folder.
- A details pane for each chat: folder, git branch, model, prompt count, transcript size and the last prompts you typed.
- Enter or double-click resumes the chat in its own folder. Type a folder path instead to start a new chat there.
- When Claude exits, the chat list comes back, so the next chat is one pick away. Esc leaves to the shell, which is still in the folder it started in. Ctrl+Q closes the tab when the launcher is the tab's start command.
- A first-run welcome screen (also in Ctrl+O) that offers the `ccl` command, the Windows Terminal profile and tab status.
- Skins: change colors, the logo and the whole scene with a small `skin.toml` and PNG pictures.
- A status menu (F1) that shows what your terminal supports, and a settings panel (Ctrl+O) with on/off switches and the skin list.
- A waiting mark on the terminal tab: a red ring on the tab icon and a `!` in the title while Claude waits for you, for launcher chats, for every Claude chat, or off (see Tab status).
- Runs on Windows (Windows Terminal), Linux and macOS.
- Reads your local `~/.claude` history only. Nothing leaves your machine.

Written in Rust: one small binary (under 2.5 MB) with no runtime to install. It starts in a few milliseconds and idles under 10 MB of memory.

## Requirements

- Claude Code, with `claude` on your PATH
- Nothing else to run it. `npx` and `npm i -g` need Node.js, the one-liners do not, and building from source needs [Rust](https://rustup.rs).
- Best in a truecolor, Unicode terminal such as Windows Terminal, kitty, WezTerm, iTerm2, GNOME Terminal or the VS Code terminal. Other terminals get a fallback: colors drop to 256 or 16, and without a UTF-8 locale every glyph is plain ASCII.

## Install

Try it without installing anything:

```bash
npx @barandev/claude-launcher
```

Keep it:

```bash
npm i -g @barandev/claude-launcher
ccl
```

That gives you two commands, `claude-launcher` and the short `ccl`. The first run shows a welcome screen (see [First run](#first-run)).

Without Node.js, use a one-liner. It downloads the release binary, checks its SHA256 sum and installs it, with no clone and no Rust:

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

On Windows it installs to `%LOCALAPPDATA%\Programs\claude-launcher` and adds that folder to your user PATH, keeping the rest of your PATH as it is. On Linux and macOS it installs to `~/.local/bin` and warns when that folder is not on your PATH. Open a new terminal afterwards. It also removes the old `source ".../claude-launcher.sh"` line from `~/.bashrc` or `~/.zshrc` if an earlier version added one.

From source, with [Rust](https://rustup.rs) (this installs `claude-launcher` only; the welcome screen can add `ccl`):

```bash
cargo install --git https://github.com/BaranDev/claude-code-launcher
```

Release binaries exist for Windows x64, Linux x64 (static), macOS arm64 and macOS x64.

### Update

Run the command you installed with again. `npm i -g @barandev/claude-launcher` installs the newest release from npm. The one-liner replaces the copy in its folder, including a `ccl` the welcome screen put there. From source, add `--force` to the `cargo install` line. `npx @barandev/claude-launcher@latest` always runs the newest release.

### First run

The first time the launcher opens, it shows a welcome screen after the intro:

| Row | What it does |
| --- | --- |
| ccl command | Puts a copy of the launcher, with the short `ccl` next to it, in the folder the one-liners use: `%LOCALAPPDATA%\Programs\claude-launcher` (added to your user PATH) or `~/.local/bin`. When another `ccl` is already on your PATH, the row is locked and shows where that one is |
| Terminal profile | Windows only. Adds a **Claude** profile to Windows Terminal as a settings fragment, so your own `settings.json` is not touched. Restart Windows Terminal to see it |
| Tab status | launcher chats, every Claude chat or off (see [Tab status](#tab-status)) |
| Animations | The intro, the outro and the sun |
| Skin | Left and Right pick a skin |

Up and Down move, Space, Left or Right change a row, Enter applies everything and opens the chat list, and Esc skips it and changes nothing. Either way it does not show again. The same rows, except Skin, are in the settings panel (Ctrl+O), where a change applies at once.

### The ccl command

After `npm i -g` or a one-liner, `ccl` launches the launcher too, the same as `claude-launcher`. `npx ccl` does not work: an unrelated package owns that name on npm, so the try-it command is the full `npx @barandev/claude-launcher`. On the rare machine that has Clozure Common Lisp, its own `ccl` command can clash with this one; use `claude-launcher` there.

### After Claude exits

When Claude exits, the chat list comes back. Esc leaves to the shell, which is still in the folder it started in. Ctrl+Q leaves with exit code 10, so a tab whose start command is the launcher can close itself. The Windows Terminal profile from the welcome screen already does this. To do the same in a Unix terminal profile, set its command to:

```bash
bash -ic 'claude-launcher; [ $? -eq 10 ] || exec bash'
```

### Windows Terminal theme

For the matching tab bar, add this theme to your Windows Terminal `settings.json` and set `"theme": "Claude"`:

```json
{
  "name": "Claude",
  "window": { "applicationTheme": "dark", "useMica": false },
  "tabRow": { "background": "#120E1EFF", "unfocusedBackground": "#120E1EFF" },
  "tab": { "background": "terminalBackground", "unfocusedBackground": "#1A1528FF", "showCloseButton": "hover" }
}
```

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
| Ctrl+O | Open the settings panel: the ccl command, Terminal profile (Windows), Tab status and Animations rows, then the skin list. Up/Down move. Enter, Space, Left or Right change a row and apply it at once (Left and Right cycle Tab status). Enter on a skin makes it active. Esc or Ctrl+O closes it |
| Ctrl+A | Turn the intro and outro animations off or on. On by default; the choice is kept in `~/.claude/launcher/settings.toml` |
| Esc or Ctrl+C | Leave to the shell |
| Ctrl+Q | Leave with exit code 10, so a tab whose start command is the launcher closes. In a normal shell it leaves like Esc |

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

The tab shows what Claude is doing. The welcome screen and the Tab status row in the settings panel (Ctrl+O) pick which chats get it:

| Setting | Chats with the status |
| --- | --- |
| launcher chats (default) | Only chats started from the launcher |
| every Claude chat | Every Claude chat, also ones you start by hand |
| off | None |

| State | Ring | Title |
| --- | --- | --- |
| working | spinning | `<chat name>` |
| your turn | red | `! <chat name>` |
| needs approval | red | `! approve <tool> · <chat name>` |
| asking a question | red | `! question · <chat name>` |
| turn failed | red | `! error · <chat name>` |

For launcher chats, the launcher writes `~/.claude/launcher/tab-hooks.json` on every run and starts `claude --settings` with it, so your own `settings.json` is not touched and your own hooks keep working. It also sets `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1` for that one `claude` process, so Claude Code does not overwrite the title, and it clears the ring and the title when `claude` exits. For every Claude chat, the same hooks are merged into `~/.claude/settings.json`, after a one-time backup; switching to another value removes them again. That merge also sets `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` in the `env` of that file, only when the key is absent, so Claude Code stops writing its own tab titles in every chat. Switching away removes the key again if the launcher added it. The chat name is the title from Ctrl+R or `/rename`, else the start of your first prompt, else the folder name. The hook is the launcher binary itself (`claude-launcher hook`), a few milliseconds per call, and it never fails a Claude session. The launcher skips the file, and F1 says why, when its own path contains a quote, backtick, dollar sign or backslash. For every Claude chat, the hook also clears the ring and the title when a chat ends.

The ring is the `OSC 9;4` progress sequence. Windows Terminal shows it on the tab, and most other terminals ignore it. A few terminals treat `OSC 9` as a desktop notification (older iTerm2 versions, for example); there, choose launcher chats or off.

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CLAUDE_LAUNCHER_NAME` | your login name | The name in the greeting |
| `CLAUDE_LAUNCHER_COLORS` | detected | `truecolor`, `256` or `16`. Set it when the detection guesses wrong |
| `CLAUDE_LAUNCHER_ASCII` | detected | `1` for plain ASCII glyphs, `0` to force Unicode |
| `CLAUDE_LAUNCHER_SKIN` | the skin saved in the settings panel (Ctrl+O) | Use this skin for one run, and on every launch while it is set (it wins over the settings panel choice) |
| `CLAUDE_CONFIG_DIR` | `~/.claude` | Claude Code's own setting for where it keeps its files. The launcher reads your chats from there, keeps its own folder (`launcher/`) there, and "every Claude chat" tab status edits the `settings.json` there. Below, `~/.claude` stands for this folder |

Settings are saved in `~/.claude/launcher/settings.toml`, your skins live in `~/.claude/launcher/skins/` and converted pictures are cached in `~/.claude/launcher/cache/`. An old `~/.claude/launcher-animations-off` file is migrated into the settings on the first run.

## Uninstall

Run this first, while the launcher is still installed:

```bash
claude-launcher uninstall
```

If it prints the usage text instead, your copy is older than 1.0.1: [update](#update) it, then run the command again.

It lists what it found and asks before it removes anything:

- the tab status hooks in `~/.claude/settings.json`, the `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` entry if the launcher added it, and `settings.json.launcher-backup`
- `~/.claude/launcher/`, with your settings, skins and cache
- the Windows Terminal profile fragment
- the `claude-launcher` and `ccl` copies that the welcome screen or a one-liner installed and, on Windows, their folder and its entry in your user PATH. The rest of your PATH stays as it is

Your chats and everything else in `~/.claude` stay. Close other launcher windows first. A theme or profile you added by hand to your own Windows Terminal `settings.json` stays too; remove it there. Then remove the package itself if you installed one: `npm rm -g @barandev/claude-launcher` or `cargo uninstall claude-launcher`.

## How it works

The `claude-launcher` binary draws the intro, reads `~/.claude/history.jsonl` and the chat transcripts, and runs the picker. When you pick a chat or a folder, it starts `claude` itself in that folder and shows the chat list again when Claude exits. There are no shell wrappers. After you leave with Esc, your shell is still in the folder it started in, not the project folder.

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

An unofficial community tool, not affiliated with or endorsed by Anthropic. Claude and Claude Code are trademarks of Anthropic.

The pixel GitHub mark comes from GitHub's own favicon. GitHub and the GitHub logo are trademarks of GitHub, Inc.
