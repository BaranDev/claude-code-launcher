# Security policy

## Reporting a vulnerability

Please report security problems privately, never in a public issue. Open the [private report form](https://github.com/BaranDev/claude-code-launcher/security/advisories/new), or the **Security** tab of this repository and choose **Report a vulnerability**. Include the version, your OS and terminal, and the steps that show the problem.

## What happens next

- You get a first reply within 3 days.
- Within 14 days you hear whether it is confirmed and when a fix is planned.
- The fix ships in a new release, and a security advisory with credit to you follows once people can update.
- Please keep the details private until that advisory is out.

## Supported versions

Only the newest release gets security fixes. Update with `ccl update` or the in-app updater.

## What the launcher touches

The launcher reads files under `~/.claude`, and the MCP servers in `~/.claude.json` for a transfer file. It starts `claude` on your machine. It writes its own files under `~/.claude/launcher/` and adds a title line to a chat when you rename it. Deleting a chat moves it to `~/.claude/launcher/trash/` for 30 days. When you choose to keep chats longer, it sets `cleanupPeriodDays` in `~/.claude/settings.json`. Tab status hooks in `~/.claude/settings.json` are added only when you pick every Claude chat. The `ccl` command, a Windows Terminal profile and a PATH entry are added when you confirm them on the welcome screen or turn them on in the settings. Undo keeps copies of the folders you turn it on for under `~/.claude/launcher/undo/`. A transfer file is treated as untrusted when you open it. Skills, agents, commands, rules, memory, hooks, MCP servers and settings the launcher does not know stay out unless you pick them. Accounts are separate Claude folders. The launcher lists the chats of all of them, copies a chat into the folder of the account you open it with, and never reads, copies or stores a login. Skins are plain data and are never executed.

On its own it only sends the update check and loads the changelog it shows, from GitHub, the npm registry or Chocolatey, and these carry nothing about you. An update you accept runs npm or the installer script. For the limits in the header it runs `claude auth status` and `claude -p "/usage"`, so Claude Code does the asking and the launcher never reads your login or token. Bug reports and feature requests open a GitHub form in your browser with your version filled in, and for a bug also your OS, terminal and skin. GitHub receives those when the page opens, and nothing is posted until you submit. The log is never in the form. The Safe by design section of [GUIDE.md](GUIDE.md#safe-by-design) has the full list, and [PRIVACY.md](PRIVACY.md) is the privacy policy.

