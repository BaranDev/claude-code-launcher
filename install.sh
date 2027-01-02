#!/bin/sh
set -eu

base_url="${CLAUDE_LAUNCHER_BASE_URL:-https://github.com/BaranDev/claude-code-launcher/releases/latest/download}"
bin_dir="$HOME/.local/bin"
work=""

fail() {
  echo "install failed: $1" >&2
  exit 1
}

clean_up() {
  [ -z "$work" ] || rm -rf "$work"
}

pick_target() {
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) echo x86_64-unknown-linux-musl ;;
    Darwin-arm64) echo aarch64-apple-darwin ;;
    Darwin-x86_64) echo x86_64-apple-darwin ;;
    *) return 1 ;;
  esac
}

hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

download_files() {
  curl -fsSL "$base_url/claude-launcher-$1" -o "$work/claude-launcher" || fail "could not download the binary"
  curl -fsSL "$base_url/SHA256SUMS" -o "$work/SHA256SUMS" || fail "could not download SHA256SUMS"
}

verify_files() {
  expected=$(awk -v name="claude-launcher-$1" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS")
  actual=$(hash_file "$work/claude-launcher")
  [ -n "$expected" ] || fail "no checksum listed for this platform"
  [ "$expected" = "$actual" ] || fail "checksum mismatch"
  chmod +x "$work/claude-launcher"
  "$work/claude-launcher" --version 2>/dev/null | grep -q '^claude-launcher ' || fail "the downloaded file does not run"
}

is_foreign() {
  [ -e "$1" ] || [ -L "$1" ] || return 1
  case "$(readlink "$1")" in
    claude-launcher | */claude-launcher | */@barandev/claude-launcher/*) return 1 ;;
  esac
  ! grep -qs "claude-launcher ccl shim" "$1"
}

place_files() {
  mkdir -p "$bin_dir"
  mv -f "$work/claude-launcher" "$bin_dir/claude-launcher"
  if is_foreign "$bin_dir/ccl"; then
    echo "warning: left $bin_dir/ccl alone because it is not ours. Use claude-launcher" >&2
    return 0
  fi
  ln -sf claude-launcher "$bin_dir/ccl"
}

drop_source_line() {
  [ -f "$1" ] || return 0
  grep -q 'source ".*claude-launcher\.sh"' "$1" || return 0
  kept="$work/rc.kept"
  status=0
  grep -v 'source ".*claude-launcher\.sh"' "$1" > "$kept" || status=$?
  [ "$status" -le 1 ] || fail "could not read $1"
  cat "$kept" > "$1"
  echo "removed the old claude-launcher.sh line from $1"
}

warn_path() {
  case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "warning: $bin_dir is not on your PATH. Add it to your shell profile." >&2 ;;
  esac
}

main() {
  target=$(pick_target) || fail "no release binary for $(uname -s) $(uname -m)"
  work=$(mktemp -d)
  trap clean_up EXIT
  download_files "$target"
  verify_files "$target"
  place_files
  drop_source_line "$HOME/.bashrc"
  drop_source_line "${ZDOTDIR:-$HOME}/.zshrc"
  command -v claude >/dev/null 2>&1 || echo "warning: claude not found on PATH" >&2
  warn_path
  echo "Installed. Run: claude-launcher"
}

main
