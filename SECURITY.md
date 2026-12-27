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

The launcher reads files under `~/.claude` and starts `claude` on your machine. It writes its own files under `~/.claude/launcher/` and adds a title line to a chat when you rename it. Deleting a chat moves it to `~/.claude/launcher/trash/` for 30 days. When you choose to keep chats longer, it sets `cleanupPeriodDays` in `~/.claude/settings.json`. Tab status hooks in `~/.claude/settings.json`, a Windows Terminal profile and a PATH entry are added only when you turn them on. Undo keeps copies of the folders you turn it on for under `~/.claude/launcher/undo/`. A packed setup is treated as untrusted when you unpack it. Skills, agents, commands, rules, memory, hooks, MCP servers and settings the launcher does not know stay out unless you pick them. Profiles are separate Claude folders, and the launcher never reads, copies or stores a login. Skins are plain data and are never executed.

Its only network requests are the update check and the changelog it shows, sent to GitHub, the npm registry or Chocolatey, and they carry nothing about you. For the limits in the header it runs `claude auth status` and `claude -p "/usage"`, so Claude Code does the asking and the launcher never reads your login or token. Bug reports and feature requests open in your browser and are sent only when you submit them. The Safe by design section of [GUIDE.md](GUIDE.md#safe-by-design) has the full list.

