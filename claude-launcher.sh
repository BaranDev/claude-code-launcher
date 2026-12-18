# Linux and macOS entry point. Source it from ~/.bashrc or ~/.zshrc, then run
# claude-launcher. It is a shell function so the folder change sticks after
# claude exits.
_claude_launcher_dir="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"

claude-launcher() {
  local pick kind dir id
  if [ -x "$_claude_launcher_dir/bin/claude-launcher" ]; then
    pick=$("$_claude_launcher_dir/bin/claude-launcher") || return
  else
    pick=$(command claude-launcher) || return
  fi
  [ -n "$pick" ] || return 0
  IFS=$'\t' read -r kind dir id <<< "$pick"
  cd -- "$dir" || return
  if [ "$kind" = resume ]; then claude --resume "$id"; else claude; fi
}
