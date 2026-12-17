# Linux and macOS entry point. Source it from ~/.bashrc or ~/.zshrc, then run
# claude-launcher. It is a shell function so the folder change sticks after
# claude exits.
_claude_launcher_py="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)/claude_launcher.py"

claude-launcher() {
  local pick kind dir id
  pick=$(python3 -I "$_claude_launcher_py") || return
  [ -n "$pick" ] || return 0
  IFS=$'\t' read -r kind dir id <<< "$pick"
  cd -- "$dir" || return
  if [ "$kind" = resume ]; then claude --resume "$id"; else claude; fi
}
