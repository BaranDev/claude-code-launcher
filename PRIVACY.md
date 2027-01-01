# Privacy

**I do not collect any personal data.** Claude Launcher has no server, no account of its own, no analytics, no crash reports and no tracking. Your chats stay on your computer.

This page covers Claude Launcher on Windows, macOS and Linux, however you installed it. You can open it from the launcher with Ctrl+O, then **Privacy**. It is an unofficial tool and not affiliated with Anthropic.

Last changed on 1 January 2027.

## What it reads

The launcher has to read your chats to list, search and reopen them. It does that on your computer.

- Your Claude Code chats and prompt history in `~/.claude`, and in the folder of every account you add
- The Claude Code settings it needs, such as how long chats are kept
- Your skills, plugins, memory and MCP servers, only when you open **Skills** or **Transfer**
- The email address of each account, which it asks Claude Code for and shows on Home and on the Accounts screen. It does not save it
- Your usage limits, which it also asks Claude Code for

It never reads, copies or saves your login or token.

## What it keeps on your computer

Its own files are in `~/.claude/launcher/`.

| What | How long |
|---|---|
| A search index with your prompts, chat titles, folder names, branch names and models | Until you remove it |
| Settings, skins, groups, saved tabs, and the names and folders of the accounts you add | Until you remove them |
| Your last known usage limits and the last update check | Until the next check replaces them |
| A log of events such as starts and changed settings. It never holds prompts, chat titles or file contents | The oldest lines go once it reaches its size limit |
| Chats you deleted, so you can bring them back | 30 days |
| Copies of what a transfer replaced | 30 days |
| Undo copies of your project folders, only if you turn Undo on | Until you remove them |

If you use several accounts, a chat you open with another account is copied into the folder of that account. If you share your Claude setup with an account, its folder also gets your Claude settings, `CLAUDE.md`, MCP servers with their keys, and the list of folders you trust. Logins are never copied. Transfer files and saved chats go where you choose to save them. Deleted chats, transfer copies and undo copies are removed by the launcher or by `ccl uninstall`.

**These files are not encrypted.** Claude Code does not encrypt its chats either. Anyone who can open your files can read them. A transfer file can hold whole chats, so keep it private.

## What goes online

The launcher sends no chats, prompts, file names, email addresses or usage numbers to me or anyone else. It makes only these requests, all over HTTPS.

| Request | Goes to | When |
|---|---|---|
| Is there a new version | GitHub, npm or Chocolatey, depending on how you installed it | At most every 3 hours, and when you ask |
| What is new in that version | GitHub | When you open the notes of an update |
| Download an update | The place you installed it from | When you accept an update |

These requests only ask for a public file or a version number. Like every website, those services see your IP address. Their own privacy policies cover that. I never see it. Links such as the tutorial open in your browser, and only when you pick them.

To stop the automatic check, press Ctrl+O and turn off **Look for updates**, or set `CLAUDE_LAUNCHER_NO_UPDATE_CHECK=1`.

## Bug reports and feature requests

These are the only things that can reach me, and only when you choose to send them. They go to the [public GitHub page of this project](https://github.com/BaranDev/claude-code-launcher/issues), where everyone can read them.

1. You press Ctrl+O and pick **Report a bug or ask for a feature**.
2. Your browser opens a GitHub form. A bug report has your launcher version, operating system, terminal and skin name filled in. A feature request has only the version. GitHub receives these details when the page opens.
3. Your log opens in your text editor. It stays on your computer unless you paste lines from it into the form.
4. Nothing is posted until you press the submit button on GitHub.

Up to version 1.2.8 the form also had the newest log lines filled in, so GitHub received them when the page opened. Version 1.2.9 stopped that.

## Claude Code

The launcher starts Claude Code for you. What you type in a chat goes from Claude Code to Anthropic, the same as without the launcher. It goes to the account that is open, also when you started the chat with another one. [Anthropic's privacy policy](https://www.anthropic.com/legal/privacy) covers all of this. Claude Code also asks Anthropic for your usage limits. To stop that, turn off **Show usage limits** in Ctrl+O. With several accounts, also turn off **Auto switch** and **Limit message** in **Accounts**.

## Remove everything

Run `ccl uninstall` before you remove the package. It shows what it found, asks first, then deletes everything in `~/.claude/launcher/`. Your Claude Code chats stay. Transfer files and saved chats stay where you saved them.

## Questions

Ask in a [GitHub issue](https://github.com/BaranDev/claude-code-launcher/issues). For something private, use the [private report form](https://github.com/BaranDev/claude-code-launcher/security/advisories/new). If this page changes, every older version stays visible in its history on GitHub.
