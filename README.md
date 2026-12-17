# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml)

A retro sunset launcher for [Claude Code](https://docs.anthropic.com/en/docs/claude-code). Open your terminal, watch the sun rise over a neon grid, then jump back into any recent chat in its own folder, or start a new one.

![Launcher intro](assets/demo.gif)

## Features

- Animated intro: a rising sun, a chrome title, a scrolling grid and shooting stars. Any key or click moves on.
- Your 50 most recent Claude Code chats, searchable, with title, age and folder.
- A details pane for each chat: folder, git branch, model, prompt count, transcript size and the last prompts you typed.
- Enter or double-click resumes the chat in its own folder. Type a folder path instead to start a new chat there.
- Runs on Windows (Windows Terminal) and Linux. macOS should work the same way but is untested.
- Reads your local `~/.claude` history only. Nothing leaves your machine.

## Requirements

- Python 3.10 or newer (standard library only)
- [fzf](https://junegunn.github.io/fzf/installation/) 0.63 or newer
- Claude Code, with `claude` on your PATH
- Best in a truecolor, Unicode terminal such as Windows Terminal, kitty, WezTerm, iTerm2, GNOME Terminal or the VS Code terminal. Other terminals get a fallback: colors drop to 256 or 16, and without a UTF-8 locale every glyph is plain ASCII.

## Install

### Windows

```powershell
git clone https://github.com/BaranDev/claude-code-launcher
cd claude-code-launcher
.\install.ps1 -Name "YourName"
```

The installer installs fzf with winget if it is missing and adds a **Claude** profile and color scheme to Windows Terminal (as a settings fragment, so your `settings.json` is not touched). Restart Windows Terminal and pick **Claude** from the tab dropdown.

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

The installer adds one `source` line to your `~/.bashrc` or `~/.zshrc`. Open a new terminal and run `claude-launcher`. To use it as your terminal's start command, set the profile command to `bash -ic 'claude-launcher; exec bash'`.

Many distributions ship an older fzf. If `fzf --version` shows anything below 0.63, grab a binary from the [fzf releases](https://github.com/junegunn/fzf/releases).

## Controls

| Key | Action |
| --- | --- |
| Any key or click | Skip the intro |
| Up, Down, mouse wheel | Move through chats |
| Typing | Filter chats |
| Enter or double-click | Resume the selected chat in its folder |
| Folder path + Enter | Start a new chat in that folder |
| Ctrl+A | Turn the intro and outro animations off or on. On by default; the choice is kept in `~/.claude/launcher-animations-off` |
| Esc | Back to the shell |

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CLAUDE_LAUNCHER_NAME` | your login name | The name in the greeting |
| `CLAUDE_LAUNCHER_COLORS` | detected | `truecolor`, `256` or `16`. Set it when the detection guesses wrong |
| `CLAUDE_LAUNCHER_ASCII` | detected | `1` for plain ASCII glyphs, `0` to force Unicode |

## How it works

`claude_launcher.py` draws the intro, reads `~/.claude/history.jsonl` and the chat transcripts, and runs fzf for the list. It prints your pick, and a small wrapper (`claude-launcher.ps1` on Windows, the `claude-launcher` shell function on Linux and macOS) changes into the folder and starts `claude`, so you stay in that folder after Claude Code exits.

## Regenerating the images

```bash
python tools/make-assets.py   # terminal background and profile icon
python tools/render-demo.py   # assets/demo.gif
```

Both need [Pillow](https://pypi.org/project/pillow/).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). Made by [Barandev](https://github.com/BaranDev).

The pixel GitHub mark is taken from GitHub's own 16 px favicon. GitHub and the GitHub logo are trademarks of GitHub, Inc.
