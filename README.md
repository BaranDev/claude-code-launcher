<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="The Claude Launcher logo, a chat bubble shaped like a winking cat">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><b>English</b> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.tr.md">Türkçe</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.zh-CN.md">简体中文</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ja.md">日本語</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ko.md">한국어</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.es.md">Español</a></p>

<p align="center"><a href="#what-you-get">What you get</a> · <a href="#skins">Skins</a> · <a href="#install">Install</a> · <a href="#safe-by-design">Safe by design</a> · <a href="#help">Help</a> · <a href="#license">License</a></p>

**Get back into any Claude Code chat, in the right folder, in seconds.**

An unofficial community tool, not affiliated with or endorsed by Anthropic.

[Claude Code](https://docs.anthropic.com/en/docs/claude-code) deletes chats you have not used for 30 days and does not tell you. The others are spread over every folder you ever worked in. This launcher puts every chat from every project in one list, opens the one you pick in its own folder, and warns you before one gets deleted.

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>Just want a quick try? `npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="Every Claude chat from every project in one list"></a>
</video>

New here? [Watch the tutorials](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md). One minute for the basics, then a short film for each feature.

## What you get

- **Every chat in one list.** Search by name or by what you typed, star the ones you need, group the rest
- **No lost chats.** See which ones Claude Code is about to delete and keep them all with one key. Deleted chats come back for 30 days
- **Many chats in one window.** They keep working in tabs or side by side, and a pop-up tells you when one needs you
- **Open the same chats again with one key.** Save your open tabs with a name, and Enter brings them all back in the same order
- **Undo.** Turn it on for a folder, then go back to how your files were before any message, also when a shell command changed them
- **Your limits at the top.** See your 5 hour and 7 day limits and when they reset
- **Transfer to another computer.** Chats, skills and settings in one file, your login stays out
- **Work and home accounts.** Each one with its own login and settings. Your chats show in all of them
- **Pixel art behind every chat.** Five skins, or make your own

[GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md) explains every feature, key, command and setting.

## Skins

Switch between them in Ctrl+O, make your own there, or let Claude make one for you in a short chat. [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md) shows how.

| Synthwave | Voyage |
| --- | --- |
| ![Synthwave skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Voyage skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| Neon sunset over a dark city, the default | Night sea in navy and gold |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Bubblegum Light skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Bubblegum Dark skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| Candy kingdom by day, pastel pink and cheerful | The same kingdom at night, calm and easy on the eyes |

| Medieval |
| --- |
| ![Medieval skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| A castle, its knights and a dragon at dusk |

## Install

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="Pixel art of a raven with a letter in front of a big moon">
</picture>
</a>
</p>

Keep it with npm. This gives you the short `ccl` command and the long `claude-launcher`.

```bash
npm i -g @barandev/claude-launcher
ccl
```

No Node.js? Use a store you already have.

| Store | For | Command |
| --- | --- | --- |
| Homebrew | macOS, Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap` then `scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows, as administrator | `choco install claude-code-launcher` |
| Cargo | Any, with Rust | `cargo install claude-code-launcher` |
| winget | Windows | Coming soon |

These install `claude-launcher`, and its welcome screen can add `ccl`. Both names do the same.

Or use a one-liner. It downloads the release binary and checks its SHA256 sum before installing.

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

It runs on Windows x64, Linux x64, macOS arm64 and macOS x64, and needs Claude Code 2.1.335 or newer. It looks best in a truecolor terminal such as Windows Terminal, kitty, WezTerm, iTerm2 or GNOME Terminal. [More about installing](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### Update

`ccl update` installs the newest release the same way you installed the launcher. A copy from a store or `cargo install` gets the command to run. [More about updates](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### Uninstall

Run `ccl uninstall` first, then remove the package the way you installed it, such as `npm rm -g @barandev/claude-launcher`. Your chats stay. [What it removes](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## Safe by design

- **No telemetry.** No analytics, no crash reports, no tracking
- **Your login is never touched.** The launcher does not read, copy or store it
- **Quiet on the network.** On its own it only looks for a new version, at most every 3 hours. For your limits it lets Claude Code ask Anthropic. You can turn both off
- **Your chats stay on your computer.** The log never holds prompts or chat titles
- **Releases you can check.** Built by GitHub Actions from public code, with checksums and signed build records

[Everything it reads, writes and sends](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design) is listed in the guide.

## Help

Press Ctrl+O and pick **Report a bug or ask for a feature**. It opens a GitHub form with the details filled in for you. To change the code, see [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md). Report security problems as described in [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md).

## License

[MIT with attribution](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE). Use it, change it and share it freely, with one rule. The barandev credit stays visible in the app. Made by [Barandev](https://github.com/BaranDev).

Claude and Claude Code are trademarks of Anthropic.

The pixel GitHub mark comes from GitHub's own favicon. GitHub and the GitHub logo are trademarks of GitHub, Inc.

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="Pixel art of a forest at dusk with a sleeping fox and a cat">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">Pixel art banners from Questlog, also made by me!</a></sub>
