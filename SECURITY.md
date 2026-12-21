# Security

Please report security problems privately: open the **Security** tab of this repository and choose **Report a vulnerability**. Do not open a public issue for them.

The launcher reads files under `~/.claude` and starts `claude` on your machine. It writes its own files under `~/.claude/launcher/` and adds a title line to a chat when you rename it. Tab status hooks in `~/.claude/settings.json`, a Windows Terminal profile and a PATH entry are added only when you turn them on. Skins are plain data and are never executed.

Its only network requests are the update check and the changelog it shows, sent to GitHub or the npm registry, and they carry nothing about you. Bug reports and feature requests open in your browser and are sent only when you submit them. The Safe by design section of the README has the full list.

