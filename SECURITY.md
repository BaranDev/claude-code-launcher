# Security

Please report security problems privately: open the **Security** tab of this repository and choose **Report a vulnerability**. Do not open a public issue for them.

The launcher reads files under `~/.claude`, writes its settings and a picture cache under `~/.claude/launcher/` and starts `claude` on your machine. Skins are plain data and are never executed. It makes no network requests.
