#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
bin="$root/bin/claude-launcher"
from_source=0

case "${1:-}" in
  "") ;;
  --from-source) from_source=1 ;;
  *) echo "usage: ./install.sh [--from-source]" >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { echo "usage: ./install.sh [--from-source]" >&2; exit 2; }

pick_target() {
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) echo x86_64-unknown-linux-musl ;;
    Darwin-arm64) echo aarch64-apple-darwin ;;
    Darwin-x86_64) echo x86_64-apple-darwin ;;
    *) return 1 ;;
  esac
}

hash_file() {
  if command -v sha256sum >/dev/null; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

download_verified() {
  local target base work
  target=$(pick_target) || { echo "no release binary for $(uname -s) $(uname -m)" >&2; return 1; }
  base="https://github.com/BaranDev/claude-code-launcher/releases/latest/download"
  work=$(mktemp -d "$root/bin/.download.XXXXXX")
  if fetch_and_check "$base" "$target" "$work"; then
    mv -f "$work/claude-launcher" "$bin"
    rm -rf "$work"
    return 0
  fi
  rm -rf "$work"
  return 1
}

fetch_and_check() {
  local base=$1 target=$2 work=$3 expected actual
  curl -fsSL "$base/claude-launcher-$target" -o "$work/claude-launcher" || { echo "download failed, building from source" >&2; return 1; }
  curl -fsSL "$base/SHA256SUMS" -o "$work/SHA256SUMS" || { echo "checksum list download failed, building from source" >&2; return 1; }
  expected=$(awk -v name="claude-launcher-$target" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS")
  actual=$(hash_file "$work/claude-launcher")
  [ -n "$expected" ] && [ "$expected" = "$actual" ] || { echo "checksum mismatch, building from source" >&2; return 1; }
  chmod +x "$work/claude-launcher"
  "$work/claude-launcher" --version 2>/dev/null | grep -q '^claude-launcher ' || { echo "downloaded file does not run, building from source" >&2; return 1; }
}

install_from_source() {
  command -v cargo >/dev/null || { echo "cargo was not found. Install Rust from https://rustup.rs and run this script again." >&2; exit 1; }
  (cd "$root" && cargo build --release)
  cp "$root/target/release/claude-launcher" "$root/bin/claude-launcher.new"
  mv -f "$root/bin/claude-launcher.new" "$bin"
}

mkdir -p "$root/bin"
if [ "$from_source" = 1 ] || ! download_verified; then install_from_source; fi
chmod +x "$bin"

command -v claude >/dev/null || echo "warning: claude not found on PATH" >&2
rc="$HOME/.bashrc"
[ "${SHELL##*/}" = zsh ] && rc="${ZDOTDIR:-$HOME}/.zshrc"
line="source \"$root/claude-launcher.sh\""
grep -qxF "$line" "$rc" 2>/dev/null || printf '\n%s\n' "$line" >> "$rc"
echo "Added to $rc. Open a new terminal and run: claude-launcher"
