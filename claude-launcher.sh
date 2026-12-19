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
  local tab_hooks="$HOME/.claude/launcher/tab-hooks.json"
  if [ ! -f "$tab_hooks" ]; then
    if [ "$kind" = resume ]; then claude --resume "$id"; else claude; fi
    return
  fi
  if [ "$kind" = resume ]; then
    CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1 claude --settings "$tab_hooks" --resume "$id"
  else
    CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1 claude --settings "$tab_hooks"
  fi
  local claude_status=$?
  printf '\033]9;4;0;0\007\033]2;\007' 2>/dev/null > /dev/tty
  return $claude_status
}
