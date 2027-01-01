# Guide

Everything the launcher does, with every key, command and setting. For a quick look, start with the [README](https://github.com/BaranDev/claude-code-launcher/blob/main/README.md) or the [tutorials](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md).

- [Your chats](#your-chats)
- [Safe by design](#safe-by-design)
- [Install](#install)
- [First run](#first-run)
- [Keys](#keys)
- [Settings](#settings)
- [Tab status](#tab-status)
- [Skins](#skins)
- [Commands](#commands)
- [Configuration](#configuration)
- [Logs and bug reports](#logs-and-bug-reports)
- [How it works](#how-it-works)
- [Building from source](#building-from-source)

## Your chats

Every chat Claude Code still has, in one list with no limit. Type a word to find one, even inside a closed group.

Ctrl+F stars a chat or a group. Ctrl+G picks chats for a group. Press Enter on each one, then Ctrl+G again to group them. Enter opens a group to show its chats.

Ctrl+D shows your chats by folder. Open a folder to see the chats inside it.

The first start reads your chats once. Later starts only read the chats that changed.

Ctrl+O opens the [settings](#settings). **Report a bug or ask for a feature** in there opens a GitHub form with the details filled in for you.

Your skin's picture sits behind every chat too. See [Skins](#skins) below.

### Never lose a chat

Claude Code deletes chats you have not used for 30 days, and it does not tell you. The launcher asks once if you want to keep them for 10 years instead, and **Keep old chats for** in Ctrl+O raises it any time. A chat that is about to go says **Gets auto-deleted in 5 days** in the list.

Ctrl+X deletes a chat you do not need. You can bring it back for 30 days with Ctrl+T, which also lists the chats Claude Code already removed and shows what you typed in them.

Moved a project? Open one of its chats, type where the folder is now, and all its chats open there from then on.

### Your limits at the top

The header shows how many chats you have, and in Agent manager mode also how much space they take on your computer. It also shows how much of your 5 hour and 7 day limits you have used and when they reset. The limits need a Claude subscription. Turn them off in Ctrl+O with **Show usage limits**.

A Claude login ends after a while, also when you use it every day. In its last 7 days a pop-up on Home tells you once a day until when it works. Run `claude auth login` to renew it.

### Agent manager mode

Run many chats at once, without thinking about terminals. **Agent manager mode** keeps chats open in tabs, shows which one needs you, and adds undo, search, accounts, moving to another computer and Vex. See it all in the [tutorial video](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md).

It is on from the start. Want the classic look? Turn it off in Ctrl+O, and on again any time. With chats open, switching asks if they should keep working or stop.

You can do everything with the mouse. Every key you see on the screen is also a button, and every row in a menu can be clicked.

Everything from here to Vex needs Agent manager mode.

### Several chats in one window

Every chat you open gets a tab in a row at the top, and keeps working while you look at another one. Home is always one key away.

| Key | What it does |
| --- | --- |
| Alt+0 | Home |
| Alt+1 to Alt+9 | A chat |
| F2, then a key | `h` Home, `1` to `9` a chat, `l` a list of all open chats, Left and Right to switch, `n` the next chat that needs you, `s` split the screen with up to four chats, `o` the next side, `a` save all open tabs, `c` switch to the next account, or answer the message about a limit, `x` close, `q` quit |
| F2 twice | Sends one F2 to the chat |

When the row is full, a counter such as `+3` shows how many chats did not fit. It gets a mark when one of them needs you. Click it to pick from all open chats.

Chats side by side share one tab, such as `1+2 Fix login │ Checkout`, in the same order as on the screen. Open another chat and the pair waits in its tab until you come back.

A mark shows what each chat is doing. `●` is working, `?` needs your answer, `!` stopped with an error, `✓` is done. `■` means Claude closed with an error or right after it started, so you can read why. Any key takes you Home from there. When a hidden chat needs you or finishes, a pop-up slides in at the top right, over whatever you are doing. Click it or press F2 then `n` to go there. It also makes a sound and sends a notification, if your terminal shows them. **Tell me when a chat needs me** in Ctrl+O turns all of that off.

When you quit with chats open, the launcher asks once. Keep them working in the background, stop them, or stay. Chats in the background show it in the list, and Enter opens them again. Closing one asks if it should go on in the background or stop. If you close the window directly, open chats stop. Their history is saved.

Tabs need **Show the skin in chats** on and a terminal with true color. On Windows they also need Claude from its own installer, not from npm.

### Open the same chats again with one key

Save all your open tabs with one name. Press Ctrl+S on Home, or F2 then `a` in a chat. The launcher keeps the chats, their order and which ones are side by side.

They wait in **Saved tabs** on Home, next to **By folder**. Press Enter and all of them open again. Ctrl+R gives them another name, and Ctrl+X removes them from the list and keeps the chats.

Chats you have open stay open. One that already runs is not started twice, the launcher goes to its tab or picks it up from the background. A chat that is open in another window is skipped, and a pop-up tells you so.

Saved tabs change only when you save again with the same name. Text you typed and did not send is not saved.

### Undo what a chat did to your files

Press Ctrl+E on a chat, pick **Undo changes**, and turn it on for this folder or for every folder. From then on the launcher saves your project before each message you send in a chat you opened with it. Pick a message to see which files would change, and go back to before it. Your current files are saved first, so you can undo the undo. Press `o` in the same list to turn it off for the folder.

Copies stay on your computer for 14 days, up to 2 GB. If your last project alone is bigger than that, its newest copy stays. Your own git history is never touched. You need git installed. Not covered are files your `.gitignore` skips, downloaded packages such as `node_modules`, files over 50 MB, folders with their own git, databases and websites.

### Read and search every chat

**Read it** in Ctrl+E opens the whole chat as a page. Jump between your messages, find words, see the files Claude changed, or press Enter to go on with it. **Save or transfer** puts a document in your Documents folder that you can open anywhere, copies the text, or puts the chat in one file for another computer.

**Search all chats** looks through your messages, Claude's answers and the files a chat changed. Typing a word on Home that no chat is named after offers the same search.

**Send a message** writes to a chat that is open in a tab, without leaving Home. It shows up when that chat is done or waits for your next message.

**Try something else** continues in a new chat, or on a copy of your files, so the original stays as it is. **See what changed** shows every file since your last commit. **What did it cost?** estimates tokens and cost, and **Show details** has the folder, branch and model.

### See everything Claude knows how to do

A skill teaches Claude one job. **Skills** in Ctrl+O lists every skill you have, from your own folder, the current project and your plugins, with what each one does. Press `f` to find one. Copy a name, paste it into a chat, done. You can also open the file of a skill and read what it tells Claude.

Three skills come with the launcher. Add or remove them in the same list.

| Skill | What it does |
| --- | --- |
| `ccl:create-ccl-skin` | Makes a launcher skin with you, in a short chat |
| `ccl:search-chats` | Lets you ask Claude what you said or decided in an older chat |
| `ccl:switch-accounts` | Switches to another of your accounts when you ask Claude for it |

### Transfer to another computer with one file

**Transfer to another computer** in Ctrl+O has two choices. **Transfer everything** saves your settings, skills, agents, commands, rules, memory, MCP servers, skins, groups and saved tabs in one file in your Documents folder. Add your chats if you want them too, all of them or the ones from the last 30 days. On the other computer, close your open chats and pick **Open a transfer file**. It finds a file in your Documents or Downloads folder by itself.

Your login is never inside. Keys in your settings and MCP servers are left out and listed, so you know what to fill in. Chats can have private text in them, so keep the file private. Opening it keeps what is already there, copies everything it replaces, and asks before it takes anything that can run a program or tell Claude what to do, such as skills, hooks and MCP servers.

At the end you get a list of what is left to do. Sign in to Claude, fill in the keys, and install your plugins again. Deleted chats and undo copies stay on the old computer.

### Several accounts, side by side

**Accounts** in Ctrl+O gives each account its own login and settings, for work and home. Your chats, groups, favorites and saved tabs show in all of them. The first one is Main, and every account shows the mail it is signed in with. Pick **Add an account**, type a name, and your browser opens for the login. Then choose **Same as Main** to use your skins, your choices in Ctrl+O and your Claude setup there too, or **Its own settings** to start with the standard ones. Pick an account in the list to open it.

Your Claude setup is your status line, permissions, hooks, plugins, skills, agents, commands, rules, `CLAUDE.md`, MCP servers and trusted folders. It comes from your first account, and its changes follow each time you switch. What you changed in the other account stays, and your logins stay apart. Skills, agents, commands and rules are links to the folders of your first account, so a change there shows in both. `s` shares the setup with an account or stops, and what is there stays.

The line at the top names the folder of the chat you had selected. Press `f` on an account to make new chats in that folder always use it, and `f` again to stop. `m` makes an account your main one. It goes first when another one is at its limit. `r` gives an account a new name. `l` signs in again, also when a login ended. `x` takes an account off the list, and its files stay on your computer.

Changing the account never touches your open chats. They keep running with the account they started with, and new chats use the one you opened. A chat you open from the list goes on with the account that is open. The launcher copies it into the folder of that account first, so Claude in that account reads what is in it. So do not open a work chat with your home account if it has to stay at work.

Press F2 then `c` to switch to the next account. The launcher remembers the account you picked last and opens with it. In a terminal, `ccl account` lists your accounts and `ccl account switch` changes the one in your open launcher windows. Undo copies, skins and your choices in Ctrl+O stay with each account.

With two accounts or more, a message at the top right tells you when the open one is almost used up and which one has room. It comes when the launcher starts and while you are in a chat, once for each limit and once more at 100%. Click it, or press F2 then `c`, and **Accounts** opens with the limits of all of them. Nothing changes until you pick one. You choose when an account counts as full, from 0 to 100% of the 7 day limit and of the 5 hour limit. Both start at 99%. Turn the message off with **Limit message** in Accounts.

**Auto switch** in Accounts opens the next account for you. The message then counts down 5 seconds before it switches. Click it, or press F2 then `c`, to stop it. Auto switch is off after that, until you turn it on again. Your main account goes first when it has room, and you go back to it when its limit is over. A chat you open at the limit starts in the next account right away. The next start opens the account you picked yourself.

A chat that stops because its account is out of usage goes on in the account that is open now, in the same tab. If it has a message you did not send, it stays where it is.

Auto switch is experimental and off until you turn it on. It shows a warning first. Anthropic's terms do not allow getting around usage limits, and an account that is used for that can be suspended. A folder with its own account never moves.

The login is Claude's own. The launcher starts it, asks Claude which mail is signed in, and picks the folder a chat starts with. It never reads, copies or stores a login.

### Vex, your companion

A small creature lives on Home and in the tab row. It naps when nothing runs and you are away, types along while a chat works, and waves when a chat needs you. It costs no tokens and sends nothing anywhere. A skin can bring its own creature, see [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md). Turn it off in Ctrl+O with **Show the companion**.

## Safe by design

The launcher is a small program that runs on your computer. Here is what it reads, writes and sends, so you can check it yourself. The short version is the [privacy page](https://github.com/BaranDev/claude-code-launcher/blob/main/PRIVACY.md).

**Reads** your chat history in `~/.claude`, the `history.jsonl` file and the chat transcripts under `projects`, plus its own folder `~/.claude/launcher/`. It reads `~/.claude/settings.json` when it adds or removes its hooks, to see how long Claude Code keeps your chats, and to pick a matching light or dark theme for them. If your company manages Claude Code, it also reads the company settings for how long chats are kept. **Skills** and **Transfer** read your skills, plugins, memory, `CLAUDE.md` and the MCP servers in `~/.claude.json`, and only when you open them.

**Writes** its own files under `~/.claude/launcher/`, such as settings, skins, saved tabs, the picture cache, the chat index, the last update check, your last known limits, the day of the last login pop-up, the folders you moved, the chats to open again after an update and the log. Renaming a chat adds a title line to that chat's transcript. Deleting a chat moves it to `~/.claude/launcher/trash/`, and it is removed for good after 30 days. Keeping chats longer sets `cleanupPeriodDays` in `~/.claude/settings.json`, only when you say so, and never to a lower number. Tab status hooks go into `~/.claude/settings.json` after a copy is kept as `settings.json.launcher-backup`, and turning the setting off takes them out again. The welcome screen can also add the `ccl` command, and on Windows a Windows Terminal profile and a user PATH entry. Those rows start switched on. Nothing is added before you press Enter, and Esc skips all of it.

Features you turn on or start write more. Undo keeps copies of the folders you turned it on for under `~/.claude/launcher/undo/`. A transfer file or a saved chat goes to the place you see on the screen. Opening a transfer file adds to `~/.claude`, and to `~/.claude.json` for MCP servers you take, and keeps a copy of everything it replaces in `~/.claude/launcher/backup/` for 30 days. On every start the launcher removes what its own updates left behind, such as old copies of the program, folders npm could not delete, and half written files older than a day. The skills from the launcher go to `~/.claude/skills/ccl/`. An account is a folder such as `~/.claude-work`. After you sign in to a new one, the launcher marks Claude's first questions as answered in its `.claude.json`, so Claude does not ask for the login a second time. A chat you open with another account, or one that stopped at a limit and goes on there, is copied into that account's folder. Deleting a chat deletes its copies too. Sending a message from Home or moving a chat to the background types into that chat for you, and only after a check that its message box is empty.

**Sends** nothing about you. The only network calls the launcher makes on its own are these.

- The update check, on by default. It asks GitHub for the newest release, the npm registry for npm installs or Chocolatey for its installs, at most every 3 hours. It sends no personal data.
- Reading a changelog from the update prompt. It downloads that version's `CHANGELOG.md` from GitHub.

It also runs short Claude Code commands in the background. `claude --version`, `claude auth status` to see if you are logged in and when that login ends, `claude agents` to see which chats are open or work in the background, and `claude -p "/usage"` for your limits, every 5 minutes at most for each account, every minute when the open one of several accounts is almost full, and once more when a chat stops with an error. `claude auth login` runs when you sign in. `claude update` and `claude stop` run only when you pick them. Claude Code asks Anthropic for the limits the same way it does when you type `/usage`, and it costs nothing. The launcher never reads your login or token. Turning off **Show usage limits** in Ctrl+O stops the `/usage` command. With several accounts, also turn off **Auto switch** and **Limit message** in Accounts.

Things you start yourself also use the network, such as **Look for an update now** in Ctrl+O, an update you accept, `ccl update` and the one-liner installers. Turn the background check off in Ctrl+O under **Look for updates**, or set `CLAUDE_LAUNCHER_NO_UPDATE_CHECK=1`. Your own checks still run when you press them.

**No telemetry.** The launcher has no analytics, crash reporting or tracking. Claude Code still talks to Anthropic when you chat, and the launcher does not change that.

**The log stays on your computer.** `~/.claude/launcher/logs/launcher.log` notes events such as starts, settings changes and update checks. It never holds your prompts, chat titles, or the names of groups and saved tabs. A bug report opens the log in your text editor, and it stays there unless you paste lines from it into the form.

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

These stores have it too. They install `claude-launcher` only, and the welcome screen can add `ccl`. Every `ccl` command in this guide also works as `claude-launcher`.

Homebrew, on macOS and Linux.

```bash
brew install barandev/tap/claude-code-launcher
```

Scoop, on Windows.

```powershell
scoop bucket add barandev https://github.com/BaranDev/homebrew-tap
scoop install barandev/claude-code-launcher
```

Chocolatey, on Windows. Open the terminal as administrator first.

```powershell
choco install claude-code-launcher
```

A new version can take a few days to show up in Chocolatey, because a person checks each one. winget is coming soon.

With [Rust](https://rustup.rs) you can build it from source.

```bash
cargo install claude-code-launcher
```

You need Claude Code 2.1.335 or newer with `claude` on your PATH. If yours is older, the launcher offers to update it. Release binaries cover Windows x64, Linux x64, macOS arm64 and macOS x64. It works best in a truecolor terminal such as Windows Terminal, kitty, WezTerm, iTerm2 or GNOME Terminal. The terminal inside a code editor keeps some shortcuts for the editor and can feel slow. The old Windows console, Git Bash and the Terminal app on a Mac have limits too. In those the launcher offers to open in a better one you already have, until you say no. Other terminals get 256 or 16 colors, and plain ASCII without a UTF-8 locale.

## First run

The first start shows a welcome screen after the intro. `ccl` and the Windows Terminal menu are already on. Change what you want and press Enter, or press Esc to skip it. It shows only once, and every row is in the settings later (Ctrl+O).

| Row | What it does |
| --- | --- |
| Open by typing ccl | Installs a copy with the short `ccl` next to it, in the same folder the one-liners use. On Windows that folder goes on your user PATH. The `ccl` from `npm i -g` counts as yours and the row switches only that alias. The row is locked when a different `ccl` is already on your PATH |
| Show in the Windows Terminal menu | Windows only. Adds a **Claude Launcher** profile to Windows Terminal as a fragment, so your own `settings.json` stays untouched. Restart Windows Terminal to see it |
| Show on the tab when Claude waits | Launcher chats, every Claude chat, or off. See [Tab status](#tab-status) |
| Animations | The intro, the outro and the sun |
| Skin | Left and Right pick a skin |

Up and Down move between rows. Space, Left or Right change a row.

After that a few questions come once, such as keeping your chats for longer. If your Claude is too old or you are not logged in, the launcher tells you what to do.

## Keys

| Key | What it does |
| --- | --- |
| Any key or click | Skip the intro |
| Up, Down, mouse wheel | Move through chats |
| Typing | Search |
| Enter or double-click | Resume the chat in its folder. On a group or folder row, open or close it. While picking chats for a group, select the chat |
| Ctrl+Enter | Open it in a tab and stay on Home, in Agent manager mode, so you can open several in a row. Some terminals send this key as Enter, press Ctrl+J there |
| Ctrl+N | Start a new chat in a folder |
| Ctrl+R | Rename the chat, or the group on a group row. A chat's new name shows in Claude Code and `claude --resume` too |
| Ctrl+F | Add the chat or group to your favorites, or take it out |
| Ctrl+G | Pick chats for a group with Enter, then press Ctrl+G again to put them into a group. Esc cancels |
| Ctrl+X | Delete the chat after asking. On a group row, remove the group and keep its chats |
| Ctrl+E | The chat menu, in Agent manager mode. Read, undo changes, try something else, save or transfer it, search all chats |
| Ctrl+T | Show deleted chats. Enter brings one back |
| Ctrl+D | Switch between your chats and the same chats by folder. In Agent manager mode also Saved tabs |
| Ctrl+S | Save all open tabs with a name, in Agent manager mode |
| `@` | Pick what to search |
| F1 | Status menu with what your terminal supports, the version and the file paths |
| Ctrl+O | [Settings](#settings), accounts, skills, transfer to another computer, skins, what's new, and a bug report or feature request |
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

## Settings

Press Ctrl+O. Enter or Space changes a row, and Left and Right go through its choices.

| Setting | What it does | At the start |
| --- | --- | --- |
| Skin | Pick a skin, make a new one or have Claude make it | Synthwave |
| Animations | The intro, the goodbye and the moving sun | On |
| Show the skin in chats | Your skin's picture and colors behind Claude's text. Plain `claude` runs when it is off, when the terminal has no true color, or when `claude` comes from npm on Windows | On |
| Accounts | See [Several accounts](#several-accounts-side-by-side) | Main |
| Skills | See what Claude can do, and add or remove the two skills of the launcher | |
| Transfer to another computer | Save everything in one file, or open one | |
| Keep old chats for | How long Claude Code keeps chats you do not use. Raise it to 90 days, 1 year or 10 years. The launcher never lowers it. If your company manages Claude Code, its number stays | 30 days, from Claude Code |
| Show usage limits | Your 5 hour and 7 day limits in the header | On |
| Chats per page | From 50 to 200 | 50 |
| Show on the tab when Claude waits | See [Tab status](#tab-status) | Launcher chats |
| Agent manager mode | See [Agent manager mode](#agent-manager-mode) | On |
| Tell me when a chat needs me | The pop-up, the sound and the notification. Only in Agent manager mode | On |
| Show the companion | See [Vex](#vex-your-companion). Only in Agent manager mode | On |
| Open by typing ccl | Adds or removes the `ccl` command | Your choice on the welcome screen |
| Show in the Windows Terminal menu | Adds or removes the **Claude Launcher** profile. Windows only | Your choice on the welcome screen |
| Look for updates | The check in the background | On |

The other rows look for an update now, play the tutorial video, show what's new in every version, report a bug or ask for a feature, and open the privacy page.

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

The chat name is the title from Ctrl+R or `/rename`, else your first prompt, else the folder name. With several chats open in one window, the ring shows the chat that needs you most and the title shows the chat you look at. On Home the title is **Claude Launcher**.

The ring is the `OSC 9;4` progress sequence. Windows Terminal shows it, and most other terminals ignore it. A few terminals, older iTerm2 versions for example, show `OSC 9` as a desktop notification, so pick launcher chats or off there.

## Skins

Make the launcher feel like your desk. A skin changes the colors, the logo, the greeting, the tab marks, the animated scene and the picture behind your chats. Five come built in, all drawn as pixel art, and you switch between them in Ctrl+O.

[See all five in the README](https://github.com/BaranDev/claude-code-launcher#skins).

Each skin opens with its own animated scene. This is Voyage.

![The Voyage intro, a ship on a night sea](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/intro/voyage.webp)

### Your skin follows you into every chat

Claude Code runs inside the launcher, so the skin's picture and colors stay behind Claude's text in any terminal tab. No terminal profile and no restart needed, and a new skin shows up in your next chat. With a light skin such as Bubblegum Light, these chats use Claude's light theme. Your own Claude settings stay as they are.

![A chat with the Synthwave picture behind it](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-chat.webp)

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
| `ccl account` | List your accounts and their limits |
| `ccl account switch [name]` | Switch your open launcher windows to another account, or to the next one |
| `ccl account main <name>` | Choose the account that goes first when another one is at its limit |
| `ccl reset` | Go back to the default settings |
| `ccl uninstall` | Remove everything the launcher set up |
| `ccl search <words> [--json]` | Search inside every chat |
| `ccl pack [--chats] <file>` | Save a transfer file with your setup, and with every chat if you add `--chats` |
| `ccl unpack [--trust] <file>` | Open a transfer file. `--trust` also takes skills, hooks and everything else that can run programs, for a file you made yourself |
| `ccl skin new <name>` | Create a skin to edit |
| `ccl skin pack <folder> [--force]` | Pack a skin folder into one `.cclskin` file |
| `ccl skin unpack <name> [--force]` | Unpack a skin file into a folder to edit |
| `ccl skin draw <file.txt> [--force]` | Turn rows of letters into a small picture, see [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md) |
| `ccl skin use <name>` | Switch to a skin |
| `ccl skin check [name\|folder\|file]` | Check a skin, the active one by default |
| `ccl --version` | Print the version |

`ccl` and `claude-launcher` are the same program. `npx ccl` is an unrelated package, so the try-it command is the full `npx @barandev/claude-launcher`. If Clozure Common Lisp owns `ccl` on your machine, use `claude-launcher`. You can turn the `ccl` alias off with **Open by typing ccl** in Ctrl+O, and it stays off after updates.

### Update

`ccl update` checks for a newer release and installs it the way you installed the launcher. An npm install updates through npm, and a one-liner or welcome screen copy reruns the one-liner. A copy from winget, Homebrew, Scoop, Chocolatey or `cargo install` gets the command to run. `npx @barandev/claude-launcher@latest` always runs the newest release, and with `npx` the update prompt starts it right away.

The launcher also looks for a new release in the background, at most every 3 hours. It talks only to GitHub, the npm registry or Chocolatey and sends nothing about you. A winget or Chocolatey copy waits until its store has the new release. When one is out, a prompt offers Update, Read changelog, Later or Skip. Turn the check off in Ctrl+O, or set `CLAUDE_LAUNCHER_NO_UPDATE_CHECK=1`.

With npm and one-liner installs, Update runs behind the scenes and your chats keep working. When it is done and your chats are at rest, the launcher offers to restart and opens the same chats again. A server or script that a chat left running stops with the restart. Pick Later and you get the new version the next time you open the launcher.

Copies older than 1.0.2 do not know `update` yet. Run the command you installed with again, either the `npm i -g` line, the one-liner or the `cargo install` line. The one-liner also updates a `ccl` that the welcome screen put in its folder.

### Reset

`ccl reset` explains what it does and asks first. It sets every setting back to the default, clears the picture cache and the log, removes the launcher hooks from `~/.claude/settings.json` and the launcher skills, and shows the welcome screen again on the next start. Your groups, saved tabs, accounts, moved folders, undo copies and deleted chats stay. If you have skins of your own, it asks whether to keep them. The `ccl` command, your PATH and the Windows Terminal profile stay.

### Uninstall

Run `ccl uninstall` before you remove the package. It lists what it found and asks first, then removes

- the launcher hooks in `~/.claude/settings.json`, the `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` entry if the launcher added it, and `settings.json.launcher-backup`
- `~/.claude/launcher/` with your settings, skins, saved tabs, cache, undo copies and the deleted chats you could still bring back
- the skills `ccl:create-ccl-skin`, `ccl:search-chats` and `ccl:switch-accounts`, if you added them
- the same files in every other account folder, such as `~/.claude-work`. The chats and the login in there stay
- the Windows Terminal profile
- the `claude-launcher` and `ccl` copies from the welcome screen or a one-liner, and on Windows their folder and its PATH entry. The rest of your PATH stays as it is

Your chats and everything else in `~/.claude` stay, and so does the time you chose to keep chats. Close other launcher windows first. If it prints the usage text instead, your copy is older than 1.0.1, so [update](#update) it first. A theme or profile you added by hand to Windows Terminal stays, so remove it there. Then remove the package if you installed one, with `npm rm -g @barandev/claude-launcher`, `brew uninstall claude-code-launcher`, `scoop uninstall claude-code-launcher`, `choco uninstall claude-code-launcher` or `cargo uninstall claude-code-launcher`. If you built it with Cargo from GitHub before 1.2.5, the last one is `cargo uninstall claude-launcher`.

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CLAUDE_LAUNCHER_NAME` | your login name | The name in the greeting |
| `CLAUDE_LAUNCHER_COLORS` | detected | `truecolor`, `256` or `16`, for when the detection guesses wrong |
| `CLAUDE_LAUNCHER_ASCII` | detected | `1` for plain ASCII glyphs, `0` to force Unicode |
| `CLAUDE_LAUNCHER_SKIN` | the skin picked in Ctrl+O | Use this skin while the variable is set, over the Ctrl+O choice |
| `CLAUDE_LAUNCHER_NO_UPDATE_CHECK` | unset | `1` turns the update check off |
| `CLAUDE_CONFIG_DIR` | `~/.claude` | Claude Code's own folder setting. The launcher reads your chats there, keeps its `launcher/` folder there and edits the `settings.json` there. In this guide `~/.claude` stands for this folder |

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

The launcher keeps a short log of what you do in `~/.claude/launcher/logs/launcher.log`. It notes when the launcher starts, how long the chat index takes and which settings you change. It never writes your prompts, chat titles, names of groups or saved tabs, file contents or tokens, and paths in your home folder show as `~`. The log stops at about 512 KB and the older half moves to `launcher.log.1`.

To report a bug or ask for a feature, press Ctrl+O, move to Report a bug or ask for a feature and press Enter. Choose Report a bug or Request a feature and press Enter again. Your browser opens the matching GitHub form with every field filled in with placeholder text to replace. The bug form also has your version, OS, terminal and skin, and GitHub receives those when the page opens. Nothing is posted until you submit. The log opens in your text editor next to it. It is not in the form, so paste the lines that help. To attach the whole log, drag `~/.claude/launcher/logs/launcher.log` into the issue. The message after the form opens names that file too.

## How it works

One Rust binary draws the intro, reads `~/.claude/history.jsonl` and your chat transcripts, and runs the picker. When you pick a chat or a folder, it starts `claude` itself in that folder, with no shell wrappers. In Agent manager mode it runs many of them at once and draws the one you look at.

## Building from source

```bash
cargo build --release
cargo test
cargo run --release
```

After `cargo run`, leaving with Ctrl+Q prints `error: process didn't exit successfully ... (exit code: 10)`. That is expected and not a bug. Ctrl+Q leaves with exit code 10 on purpose so a terminal tab that runs the launcher can close itself, and cargo reports any code other than 0 this way. Esc leaves with code 0 and prints nothing.

The picture generators are Rust examples. The last two lines need ImageMagick and ffmpeg.

```bash
cargo run --release --example render_demo   # target/demo.gif
cargo run --release --example render_demo -- target/intro-voyage.gif voyage  # one skin's intro
cargo run --release --example render_skins  # assets/skins/*.png
cargo run --release --example render_showcase  # assets/showcase/*.png
for f in assets/showcase/*.png assets/skins/*.png; do magick "$f" -define webp:lossless=true "${f%.png}.webp" && rm "$f"; done
ffmpeg -i target/intro-voyage.gif -c:v libwebp_anim -lossless 1 -loop 0 assets/intro/voyage.webp
```

`cargo test --release --test budgets -- --ignored --nocapture` checks start time, memory, frame time, binary size and search time against the budgets.
