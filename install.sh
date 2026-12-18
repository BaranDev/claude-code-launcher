#!/usr/bin/env bash
# Installs the launcher binary into bin/ (release download, or a local cargo build)
# and adds the claude-launcher command to your shell (bash or zsh).
# Usage: ./install.sh [--from-source]
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
bin="$root/bin/claude-launcher"
from_source=0
[ "${1:-}" = "--from-source" ] && from_source=1

pick_target() {
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) echo x86_64-unknown-linux-musl ;;
    Darwin-arm64) echo aarch64-apple-darwin ;;
    Darwin-x86_64) echo x86_64-apple-darwin ;;
    *) return 1 ;;
  esac
}

install_from_release() {
  local target url
  target=$(pick_target) || { echo "no release binary for $(uname -s) $(uname -m)" >&2; return 1; }
  url="https://github.com/BaranDev/claude-code-launcher/releases/latest/download/claude-launcher-$target"
  curl -fsSL "$url" -o "$bin" || { echo "could not download $url" >&2; rm -f "$bin"; return 1; }
}

install_from_source() {
  command -v cargo >/dev/null || { echo "cargo was not found. Install Rust from https://rustup.rs and run this script again." >&2; exit 1; }
  (cd "$root" && cargo build --release)
  cp "$root/target/release/claude-launcher" "$bin"
}

mkdir -p "$root/bin"
if [ "$from_source" = 1 ] || ! install_from_release; then install_from_source; fi
chmod +x "$bin"

command -v claude >/dev/null || echo "warning: claude not found on PATH" >&2
rc="$HOME/.bashrc"
[ "${SHELL##*/}" = zsh ] && rc="${ZDOTDIR:-$HOME}/.zshrc"
line="source \"$root/claude-launcher.sh\""
grep -qxF "$line" "$rc" 2>/dev/null || printf '\n%s\n' "$line" >> "$rc"
echo "Added to $rc. Open a new terminal and run: claude-launcher"
