#!/usr/bin/env bash
# Adds the claude-launcher command to your shell (bash or zsh).
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
for tool in python3 fzf claude; do
  command -v "$tool" >/dev/null || echo "warning: $tool not found on PATH" >&2
done
rc="$HOME/.bashrc"
[ "${SHELL##*/}" = zsh ] && rc="${ZDOTDIR:-$HOME}/.zshrc"
line="source \"$root/claude-launcher.sh\""
grep -qxF "$line" "$rc" 2>/dev/null || printf '\n%s\n' "$line" >> "$rc"
echo "Added to $rc. Open a new terminal and run: claude-launcher"
