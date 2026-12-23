# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

**Get back into any Claude Code chat, in the right folder, in seconds.**

An unofficial community tool, not affiliated with or endorsed by Anthropic.

You run [Claude Code](https://docs.anthropic.com/en/docs/claude-code) in a dozen projects. Each chat lives in the folder it started in, so getting back to one means remembering where it was, going there and resuming it. This launcher shows your recent chats from every project in one list. Pick one and it opens right there.

```bash
npx @barandev/claude-launcher
```

![Launcher intro](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/intro/voyage.webp)

![Every Claude Code chat from every project in one list](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp)

## What you get

Every chat Claude Code still has, in one list with no limit. Star the ones you use most, group the rest and switch to a tree of folders when you think by project.

![Starred chats and two groups, one open and one closed](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/showcase/chats-favorites-groups.webp)

Ctrl+F stars a chat or a group. Ctrl+G picks chats for a group. Press Enter on each one, then Ctrl+G again to group them. Enter opens a group to show its chats.

![Folder tree with two folders open](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/showcase/folder-view.webp)

Ctrl+D switches to the Folder View tab. Open a folder to see the chats inside it.

![A search for fix with a match in a closed group](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/showcase/search.webp)

Search covers every chat, even the ones inside a closed group. Each match shows its group name.

![The indexing screen with a tip](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/showcase/loading-tips.webp)

The first start reads your chats once. Later starts only read the chats that changed, and tips rotate while you wait.

![The settings panel with chats per page and skins](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/showcase/settings.webp)

Ctrl+O sets how many chats a page shows and picks a skin. **Report a bug or ask for a feature** opens a GitHub form with the details filled in for you.

Your skin's picture sits behind every chat too. See [Skins](#skins) below.

### Never lose a chat

Claude Code deletes chats you have not used for 30 days, and it does not tell you. The launcher asks once if you want to keep them for 10 years instead. A chat that is about to go says **Gets auto-deleted in 5 days** in the list.

Ctrl+X deletes a chat you do not need. You can bring it back for 30 days with Ctrl+T, which also lists the chats Claude Code already removed and shows what you typed in them.

Moved a project? Open one of its chats, type where the folder is now, and all its chats open there from then on.

### Your limits at the top

The header shows how much of your 5 hour and 7 day limits you have used and when they reset. It needs a Claude subscription and Claude Code 2.1.317 or newer. Turn it off in Ctrl+O with **Show usage limits**.

### Agent manager mode

Run many chats at once, without thinking about terminals. **Agent manager mode** (experimental) is a second look for the launcher. It keeps chats open in tabs, shows which one needs you, and adds undo, search, accounts, moving to another computer and Vex.

Turn it on in Ctrl+O, and off again any time. The classic look stays exactly as it was. With chats open, switching back asks if they should keep working or stop.

You can do everything with the mouse. Every key you see on the screen is also a button, and every row in a menu can be clicked.

Everything from here to Vex needs Agent manager mode.

### Several chats in one window

Every chat you open gets a tab in a row at the top, and keeps working while you look at another one. Home is always one key away.

| Key | What it does |
| --- | --- |
| Alt+0 | Home |
| Alt+1 to Alt+9 | A chat |
| F2, then a key | `h` Home, `1` to `9` a chat, Left and Right to switch, `n` the next chat that needs you, `s` split the screen with up to four chats, `o` the next side, `x` close, `q` quit |
| F2 twice | Sends one F2 to the chat |

Chats side by side share one tab, such as `1+2 Fix login │ Checkout`, in the same order as on the screen. Open another chat and the pair waits in its tab until you come back.

A mark shows what each chat is doing. `●` is working, `?` needs your answer, `!` stopped with an error, `✓` is done. When a hidden chat needs you or finishes, a pop-up slides in at the top right, over whatever you are doing. Click it or press F2 then `n` to go there. It also makes a sound and sends a notification, if your terminal shows them. One setting turns all of that off.

When you quit with chats open, the launcher asks once. Keep them working in the background, stop them, or stay. Chats in the background show it in the list, and Enter opens them again. Closing one asks if it should go on in the background or stop. If you close the window directly, open chats stop. Their history is saved.

Tabs need **Show the skin in chats** on, a terminal with true color, and Claude from its own installer.

### Undo what a chat did to your files

Press Ctrl+E on a chat, pick **Undo changes**, and turn it on for the folder. From then on the launcher saves your project before each message you send. Pick a message to see which files would change, and go back to before it. Your current files are saved first, so you can undo the undo.

Copies stay on your computer for 14 days, up to 2 GB. Your own git history is never touched. You need git installed. Not covered are files your `.gitignore` skips, files over 50 MB, folders with their own git, databases and websites.

### Read and search every chat

**Read it** in Ctrl+E opens the whole chat as a page. Jump between your messages, find words, see the files Claude changed, or press Enter to go on with it. **Save or transfer** makes a document you can open anywhere, copies the text, or puts the chat in one file for another computer.

**Search all chats** looks through your messages, Claude's answers and the files a chat changed. Typing a word on Home that no chat is named after offers the same search.

**Try something else** continues in a new chat, or on a copy of your files, so the original stays as it is. **See what changed** shows every file since your last commit. **What did it cost?** estimates tokens and cost, and **Show details** has the folder, branch and model.

### See everything Claude knows how to do

A skill teaches Claude one job. **Skills** in Ctrl+E lists every skill you have, from your own folder, the current project and your plugins, with what each one does. Copy a name, paste it into a chat, done.

Two skills come with the launcher. Add or remove them in the same list.

| Skill | What it does |
| --- | --- |
| `ccl:create-ccl-skin` | Makes a launcher skin with you, in a short chat |
| `ccl:search-chats` | Lets you ask Claude what you said or decided in an older chat |

### Transfer to another computer with one file

**Transfer to another computer** in Ctrl+E has two choices. **Transfer everything** saves your settings, skills, agents, commands, rules, memory, MCP servers, skins and groups in one file. Add your chats if you want them too. On the other computer, open the launcher and pick **Open a transfer file**.

Your login is never inside. Keys in your settings and MCP servers are left out and listed, so you know what to fill in. Chats can have private text in them, so keep the file private. Opening it keeps what is already there, copies everything it replaces, and asks before it takes anything that can run a program or tell Claude what to do, such as skills, hooks and MCP servers.

### Several accounts, side by side

**Accounts** in Ctrl+E gives each account its own login, settings and chats, for work and home. Add one, sign in once through Claude, and switch in two keys. Press `f` to make new chats in a folder always use one account.

There is an experimental choice for when an account reaches its usage limit. The launcher can ask to continue with your next account, or do it by itself. It is off until you turn it on, and it shows a warning first, because changing accounts to get around limits is a grey area in Anthropic's terms. A folder with its own account never moves.

The launcher only picks the folder a chat starts with. It never reads, copies or stores a login.

### Vex, your companion

A small creature lives on Home and in the tab row. It naps when nothing runs, types along while a chat works, and waves when a chat needs you. It costs no tokens and sends nothing anywhere. A skin can bring its own creature, see [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md). Turn it off in Ctrl+O with **Show the companion**.

## Features

- Every chat from every project, with no limit
- A warning before Claude Code deletes a chat, and one key to keep them all
- Deleted chats come back for 30 days
- Your 5 hour and 7 day limits in the header
- Search by chat name or by what you typed, across every chat
- Favorites with Ctrl+F and groups with Ctrl+G
- Folder view with Ctrl+D
- Resumes in the chat's own folder
- New chat in any folder
- Chat details at a glance
- Back to the list when Claude exits
- Red tab when Claude waits for you
- Your skin's picture and colors behind every chat, in any terminal
- A skin editor with a live preview in Ctrl+O
- Skins that Claude makes for you in a short chat
- Custom skins in one shareable file
- A local action log, and bug reports and feature requests from Ctrl+O
- Animated retro intro
- Windows, Linux and macOS
- No telemetry, the launcher itself only checks for updates
- One small Rust binary, starts in milliseconds

## Safe by design

The launcher is a small program that runs on your computer. Here is what it reads, writes and sends, so you can check it yourself.

**Reads** your chat history in `~/.claude`, the `history.jsonl` file and the chat transcripts under `projects`, plus its own folder `~/.claude/launcher/`. It reads `~/.claude/settings.json` when it adds or removes its hooks and to see how long Claude Code keeps your chats.

**Writes** its own files under `~/.claude/launcher/`, such as settings, skins, the picture cache, the chat index, the last update check, your last known limits, the folders you moved and the log. Renaming a chat adds a title line to that chat's transcript. Deleting a chat moves it to `~/.claude/launcher/trash/`, and it is removed for good after 30 days. Keeping chats longer sets `cleanupPeriodDays` in `~/.claude/settings.json`, only when you say so, and never to a lower number. Tab status hooks go into `~/.claude/settings.json` after a copy is kept as `settings.json.launcher-backup`, and turning the setting off takes them out again. On Windows, the welcome screen can also add a Windows Terminal profile and a user PATH entry, and only when you pick those rows.

Features you turn on or start write more. Undo keeps copies of the folders you turned it on for under `~/.claude/launcher/undo/`. A transfer file goes to the place you see on the screen. Opening one adds to `~/.claude` and keeps a copy of everything it replaces in `~/.claude/launcher/backup/`. A profile is a folder such as `~/.claude-work`. Sending a message from Home or moving a chat to the background types into that chat for you, and only after a check that its message box is empty.

**Sends** nothing about you. The only network calls the launcher makes on its own are these.

- The update check, on by default. It asks GitHub for the newest release, or the npm registry for npm installs, at most every 3 hours. It sends no personal data.
- Reading a changelog from the update prompt. It downloads that version's `CHANGELOG.md` from GitHub.

It also runs three short Claude Code commands in the background when the list opens. `claude --version`, `claude auth status` to see if you are logged in, and `claude -p "/usage"` for your limits, at most every 5 minutes. Claude Code asks Anthropic for the limits the same way it does when you type `/usage`, and it costs nothing. The launcher never reads your login or token. Turning off **Show usage limits** in Ctrl+O stops the `/usage` command.

Things you start yourself also use the network, such as Check now in Ctrl+O, `ccl update` and the one-liner installers. Turn the background check off in Ctrl+O under **Update checks**, or set `CLAUDE_LAUNCHER_NO_UPDATE_CHECK=1`. Your own checks still run when you press them.

**No telemetry.** The launcher has no analytics, crash reporting or tracking. Claude Code still talks to Anthropic when you chat, and the launcher does not change that.

**The log stays on your computer.** `~/.claude/launcher/logs/launcher.log` notes events such as starts, settings changes and update checks. It never holds your prompts, chat titles or group names. The newest lines go into a bug report form only when you open one, and the form reaches GitHub only when you submit it.

**Open source, built in public.** The code and the MIT license with attribution are public. CI runs the tests on Linux, Windows and macOS for every pull request into a release branch and before each release. Release binaries are built by GitHub Actions from a tagged commit.

**Verify a download.** Every release has a `SHA256SUMS` file, and the one-liner installers check it. Releases from 1.1.3 on also carry a build attestation, so you can check where a file came from.

```bash
sha256sum -c SHA256SUMS
gh attestation verify <file> --repo BaranDev/claude-code-launcher
npm audit signatures
```

Npm releases carry a provenance record, and `npm audit signatures` checks it for the packages in your project.

To report a security problem, follow [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md).

## Install

Try it without installing anything.

```bash
npx @barandev/claude-launcher
```

Keep it. This gives you the short `ccl` command and the long `claude-launcher`.

```bash
npm i -g @barandev/claude-launcher
ccl
```

No Node.js? Use a one-liner. It downloads the release binary and checks its SHA256 sum before installing.

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

On Windows the one-liner installs to `%LOCALAPPDATA%\Programs\claude-launcher` and adds that folder to your user PATH, leaving the rest of your PATH as it is. On Linux and macOS it installs to `~/.local/bin` and warns when that folder is not on your PATH. Open a new terminal afterwards. It also removes the `source` line an old version added to `~/.bashrc` or `~/.zshrc`.

With [Rust](https://rustup.rs) you can build it from source. This installs `claude-launcher` only, and the welcome screen can add `ccl`.

```bash
cargo install --git https://github.com/BaranDev/claude-code-launcher
```

You need Claude Code with `claude` on your PATH. Release binaries cover Windows x64, Linux x64, macOS arm64 and macOS x64. It looks best in a truecolor terminal such as Windows Terminal, kitty, WezTerm, iTerm2, GNOME Terminal or the VS Code terminal. Other terminals get 256 or 16 colors, and plain ASCII without a UTF-8 locale.

## First run

The first start shows a welcome screen after the intro. Turn on what you want and press Enter, or press Esc to skip it. It shows only once, and every row except Skin is in the settings panel later (Ctrl+O).

| Row | What it does |
| --- | --- |
| Open by typing ccl | Installs a copy with the short `ccl` next to it, in the same folder the one-liners use. On Windows that folder goes on your user PATH. The `ccl` from `npm i -g` counts as yours and the row switches only that alias. The row is locked when a different `ccl` is already on your PATH |
| Show in the Windows Terminal menu | Windows only. Adds a **Claude** profile to Windows Terminal as a fragment, so your own `settings.json` stays untouched. Restart Windows Terminal to see it |
| Show on the tab when Claude waits | Launcher chats, every Claude chat, or off. See [Tab status](#tab-status) |
| Animations | The intro, the outro and the sun |
| Skin | Left and Right pick a skin |

Up and Down move between rows. Space, Left or Right change a row.

The settings panel (Ctrl+O) also has **Show the skin in chats**. It shows the skin's picture and terminal colors behind Claude's text in any terminal and tab, and it is on by default. Plain `claude` runs instead when it is off, the terminal lacks truecolor, or `claude` is an npm `claude.cmd` shim on Windows.

## Keys

| Key | What it does |
| --- | --- |
| Any key or click | Skip the intro |
| Up, Down, mouse wheel | Move through chats |
| Typing | Search |
| Enter or double-click | Resume the chat in its folder. On a group or folder row, open or close it. While picking chats for a group, select the chat |
| Ctrl+N | Start a new chat in a folder |
| Ctrl+R | Rename the chat, or the group on a group row. A chat's new name shows in Claude Code and `claude --resume` too |
| Ctrl+F | Add the chat or group to your favorites, or take it out |
| Ctrl+G | Pick chats for a group with Enter, then press Ctrl+G again to put them into a group. Esc cancels |
| Ctrl+X | Delete the chat after asking. On a group row, remove the group and keep its chats |
| Ctrl+E | The chat menu, in Agent manager mode. Read, undo changes, try something else, save or transfer, search all chats |
| Ctrl+T | Show deleted chats. Enter brings one back |
| Ctrl+D | Switch between the All Chats and Folder View tabs |
| `@` | Pick what to search |
| F1 | Status menu with what your terminal supports, the version and the file paths |
| Ctrl+O | Settings, skins, chats per page, how long chats are kept, and a bug report or feature request |
| Ctrl+A | Animations on or off |
| Ctrl+L | Play the intro again |
| Esc or Ctrl+C | Leave to the shell. In Agent manager mode Esc clears the search first |
| Ctrl+Q | Leave and close the tab, when the launcher is the tab's start command |
| Ctrl+K | Show every action you can take on this screen, then press or click one. The bottom bar lists the main ones |

### Search

The search bar starts with `@name`. Put a scope token anywhere in the bar to change what is searched.

| Token | Searches |
| --- | --- |
| `@name` | Chat titles and folder names, fuzzy |
| `@prompt` | Everything you typed in each chat. Every word must appear in one prompt, in any order |
| `@folder` | Folders instead of chats, to start a new chat |

Type `@` to open the list of tokens. Use `@name` and `@prompt` together to search both. Name matches come first, and the details pane shows the prompt that matched.

### New chat

Press Ctrl+N or type `@folder` to see the folders of your recent chats, newest first. Type to filter them, or type a path like `~/code` or `D:\work` to browse the disk. Tab opens a folder, Enter starts a new chat in it and Esc goes back. A path that does not exist yet asks `create <path> and start a chat there?` first, and Enter creates it. With no chats at all, the launcher opens here.

### After Claude exits

The chat list comes back, ready for your next pick. Esc leaves to the shell, still in the folder it started in. Ctrl+Q leaves with exit code 10, so a terminal tab that runs the launcher can close itself. The Windows Terminal profile from the welcome screen does this already. For a Unix terminal profile, use this as its command.

```bash
bash -ic 'claude-launcher; [ $? -eq 10 ] || exec bash'
```

## Tab status

The terminal tab shows what Claude is doing, so you can work in another tab and still see when Claude needs you.

| State | Ring | Title |
| --- | --- | --- |
| working | spinning | `<chat name>` |
| your turn | red | `! <chat name>` |
| needs approval | red | `! approve <tool> · <chat name>` |
| asking a question | red | `! question · <chat name>` |
| turn failed | red | `! error · <chat name>` |

Pick which chats get it in the welcome screen or the settings panel (Ctrl+O).

| Setting | Chats with the status |
| --- | --- |
| launcher chats (default) | Only chats started from the launcher |
| every Claude chat | Every Claude chat, also the ones you start by hand |
| off | None |

Launcher chats get their hooks through `claude --settings`, so your own `settings.json` and hooks stay untouched. Every Claude chat merges the same hooks into `~/.claude/settings.json` after a one-time backup, and switching to another setting removes them again. Both set `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` so Claude Code does not overwrite the title, and the launcher removes that key from your `settings.json` only if it added it. The hook is the launcher binary itself. It takes a few milliseconds and never fails a Claude session. When the launcher's own path contains a quote, backtick, dollar sign or backslash, it skips the hooks and F1 says why.

The chat name is the title from Ctrl+R or `/rename`, else your first prompt, else the folder name.

The ring is the `OSC 9;4` progress sequence. Windows Terminal shows it, and most other terminals ignore it. A few terminals, older iTerm2 versions for example, show `OSC 9` as a desktop notification, so pick launcher chats or off there.

## Skins

Make the launcher feel like your desk. A skin changes the colors, the logo, the greeting, the tab marks, the animated scene and the picture behind your chats. Three come built in, and you switch between them in Ctrl+O.

| Synthwave | Bubblegum | Voyage |
| --- | --- | --- |
| ![Synthwave skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Bubblegum skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Voyage skin](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| Neon sunset over a dark city, the default | Pastel pink, light and cheerful | Night sea in navy and gold |
| ![Synthwave intro](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/intro/synthwave.webp) | ![Bubblegum intro](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/intro/bubblegum.webp) | ![Voyage intro](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/intro/voyage.webp) |

Each skin opens with its own animated scene.

### Your skin follows you into every chat

Claude Code runs inside the launcher, so the skin's picture and colors stay behind Claude's text in any terminal tab. No terminal profile and no restart needed, and a new skin shows up in your next chat.

| Synthwave | Bubblegum | Voyage |
| --- | --- | --- |
| ![A Claude chat on synthwave](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-chat.webp) | ![A Claude chat on bubblegum](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-chat.webp) | ![A Claude chat on voyage](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-chat.webp) |

### Make your own

Build one in the editor in Ctrl+O, let Claude make one for you from a short chat, or edit a single `.cclskin` file by hand. One file holds the whole skin, so sharing it is sending one file.

```bash
ccl skin new my-skin
ccl skin check my-skin
```

[SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md) walks you through it and lists the limits.

## Commands

| Command | What it does |
| --- | --- |
| `ccl` | Open the launcher |
| `ccl update` | Update to the newest release |
| `ccl reset` | Go back to the default settings |
| `ccl uninstall` | Remove everything the launcher set up |
| `ccl search <words> [--json]` | Search inside every chat |
| `ccl pack [--chats] <file>` | Save your setup in one file, with every chat if you add `--chats` |
| `ccl unpack [--trust] <file>` | Bring a packed setup here. `--trust` also takes skills, hooks and everything else that can run programs, for a file you made yourself |
| `ccl skin new <name>` | Create a skin to edit |
| `ccl skin pack <folder> [--force]` | Pack a skin folder into one `.cclskin` file |
| `ccl skin unpack <name> [--force]` | Unpack a skin file into a folder to edit |
| `ccl skin use <name>` | Switch to a skin |
| `ccl skin check [name\|folder\|file]` | Check a skin, the active one by default |
| `ccl --version` | Print the version |

`ccl` and `claude-launcher` are the same program. `npx ccl` is an unrelated package, so the try-it command is the full `npx @barandev/claude-launcher`. If Clozure Common Lisp owns `ccl` on your machine, use `claude-launcher`. You can turn the `ccl` alias off in the ccl command row of Ctrl+O, and it stays off after updates.

### Update

`ccl update` checks for a newer release and installs it the way you installed the launcher. An npm install updates through npm, and a one-liner or welcome screen copy reruns the one-liner. A `cargo install` copy gets the command to run. `npx @barandev/claude-launcher@latest` always runs the newest release.

The launcher also looks for a new release in the background, at most every 3 hours. It talks only to GitHub or the npm registry and sends nothing about you. When one is out, a prompt offers Update, Read changelog, Later or Skip. Turn the check off in Ctrl+O, or set `CLAUDE_LAUNCHER_NO_UPDATE_CHECK=1`.

Copies older than 1.0.2 do not know `update` yet. Run the command you installed with again, either the `npm i -g` line, the one-liner or the `cargo install` line. The one-liner also updates a `ccl` that the welcome screen put in its folder.

### Reset

`ccl reset` explains what it does and asks first. It sets skin, animations and tab status back to the defaults, clears the picture cache, removes the launcher hooks from `~/.claude/settings.json` and shows the welcome screen again on the next start. If you have skins of your own, it asks whether to keep them. The `ccl` command, your PATH and the Windows Terminal profile stay.

### Uninstall

Run `ccl uninstall` before you remove the package. It lists what it found and asks first, then removes

- the launcher hooks in `~/.claude/settings.json`, the `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` entry if the launcher added it, and `settings.json.launcher-backup`
- `~/.claude/launcher/` with your settings, skins, cache and the deleted chats you could still bring back
- the Windows Terminal profile
- the `claude-launcher` and `ccl` copies from the welcome screen or a one-liner, and on Windows their folder and its PATH entry. The rest of your PATH stays as it is

Your chats and everything else in `~/.claude` stay, and so does the time you chose to keep chats. Close other launcher windows first. If it prints the usage text instead, your copy is older than 1.0.1, so [update](#update) it first. A theme or profile you added by hand to Windows Terminal stays, so remove it there. Then remove the package if you installed one, with `npm rm -g @barandev/claude-launcher` or `cargo uninstall claude-launcher`.

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CLAUDE_LAUNCHER_NAME` | your login name | The name in the greeting |
| `CLAUDE_LAUNCHER_COLORS` | detected | `truecolor`, `256` or `16`, for when the detection guesses wrong |
| `CLAUDE_LAUNCHER_ASCII` | detected | `1` for plain ASCII glyphs, `0` to force Unicode |
| `CLAUDE_LAUNCHER_SKIN` | the skin picked in Ctrl+O | Use this skin while the variable is set, over the Ctrl+O choice |
| `CLAUDE_LAUNCHER_NO_UPDATE_CHECK` | unset | `1` turns the update check off |
| `CLAUDE_CONFIG_DIR` | `~/.claude` | Claude Code's own folder setting. The launcher reads your chats there, keeps its `launcher/` folder there and edits the `settings.json` there. In this README `~/.claude` stands for this folder |

The launcher keeps its settings in `~/.claude/launcher/settings.toml`, your skins in `~/.claude/launcher/skins/` and converted pictures in `~/.claude/launcher/cache/`.

### Windows Terminal theme

For a matching tab bar, add this theme to your Windows Terminal `settings.json` and set `"theme": "Claude"`.

```json
{
  "name": "Claude",
  "window": { "applicationTheme": "dark", "useMica": false },
  "tabRow": { "background": "#120E1EFF", "unfocusedBackground": "#120E1EFF" },
  "tab": { "background": "terminalBackground", "unfocusedBackground": "#1A1528FF", "showCloseButton": "hover" }
}
```

## Logs and bug reports

The launcher keeps a short log of what you do in `~/.claude/launcher/logs/launcher.log`. It notes when the launcher starts, how long the chat index takes and which settings you change. It never writes your prompts, chat titles, group names, file contents or tokens, and paths in your home folder show as `~`. The log stops at about 512 KB and the older half moves to `launcher.log.1`.

To report a bug or ask for a feature, press Ctrl+O, move to Report a bug or request a feature under Issues and press Enter. Choose Report a bug or Request a feature and press Enter again. Your browser opens the matching GitHub form with every field filled in with placeholder text to replace. The bug form also has your version, OS, terminal, skin and the newest log lines, so read them before you submit. To attach the whole log, drag `~/.claude/launcher/logs/launcher.log` into the issue. The message after the form opens names that file too.

## How it works

One Rust binary draws the intro, reads `~/.claude/history.jsonl` and your chat transcripts, and runs the picker. When you pick a chat or a folder, it starts `claude` itself in that folder, with no shell wrappers. Nothing about you leaves your machine.

## Building from source

```bash
cargo build --release
cargo test
cargo run --release
```

After `cargo run`, leaving with Ctrl+Q prints `error: process didn't exit successfully ... (exit code: 10)`. That is expected and not a bug. Ctrl+Q leaves with exit code 10 on purpose so a terminal tab that runs the launcher can close itself, and cargo reports any code other than 0 this way. Esc leaves with code 0 and prints nothing.

The picture generators are Rust examples.

```bash
cargo run --release --example make_assets   # terminal background and profile icon
cargo run --release --example render_demo   # target/demo.gif
cargo run --release --example render_demo -- target/intro-voyage.gif voyage  # one skin's intro
cargo run --release --example render_skins  # assets/skins/*.png
cargo run --release --example render_showcase  # assets/showcase/*.png
for f in assets/showcase/*.png assets/skins/*.png; do magick "$f" -define webp:lossless=true "${f%.png}.webp" && rm "$f"; done
ffmpeg -i target/intro-voyage.gif -c:v libwebp_anim -lossless 1 -loop 0 assets/intro/voyage.webp
```

`cargo test --release --test budgets -- --ignored --nocapture` checks start time, memory, frame time, binary size and search time against the budgets.

## Contributing

See [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md). Report security problems privately as described in [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md).

## License

MIT, plus one rule. Keep the barandev credit visible in the app.

[MIT with attribution](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE). Use it, change it and share it freely, as long as the barandev credit stays visible in the app. Made by [Barandev](https://github.com/BaranDev).

Claude and Claude Code are trademarks of Anthropic.

The pixel GitHub mark comes from GitHub's own favicon. GitHub and the GitHub logo are trademarks of GitHub, Inc.
