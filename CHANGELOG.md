# Changelog

## 1.1.2
- The terminal tab is titled Claude Launcher while the launcher is open, and gets its own title back when you leave
- Every chat shows in the list now, not only the newest 50
- The first start after the update reads your chats once and keeps the list up to date after that
- Ctrl+F adds a chat or group to your favorites
- Mark chats with Ctrl+S and put them in a group with Ctrl+G
- Rename a group with Ctrl+R and remove it with Ctrl+X, and its chats stay in the list
- Ctrl+D switches between your chats and a folder view
- Choose how many chats each page shows in Ctrl+O

## 1.1.1
- When Claude helps you make a skin, it asks which language you want for the greetings instead of guessing
- The skin helper updates itself when a new version comes out, and asks before replacing a ccl-skin skill you made yourself
- Updating right after a new release no longer fails with "No matching version found"

## 1.1.0
- Your skin's picture and colors now sit behind your Claude chats and the chat list, in any terminal
- Two new skins, Bubblegum and Voyage, and fresh logos for all three
- Make your own skin in Ctrl+O with a live preview, or let Claude make one for you
- A skin is now one small file that is easy to share
- The launcher tells you when an update is ready and shows what's new after you update
- Check for updates any time from Ctrl+O
- You can turn off the `ccl` shortcut in Ctrl+O and it stays off
- The shortcut bar shows every shortcut and scrolls when the window is narrow
- Borders and letters like ğ now show when Windows Terminal opens from Start or Run
- Updating no longer fails while an older copy of the launcher is still open
- The license now asks copies and forks to keep the barandev credit visible

## 1.0.2
- `ccl update` checks for the newest release and updates in the way you installed
- `ccl reset` clears settings, cache and hooks, and can keep your skins
- A rewritten README

## 1.0.1
- `claude-launcher uninstall` lists what the launcher set up and removes it after you confirm

## 1.0.0
- The launcher is rewritten in Rust
- Easy install with npm, one-liners, the `ccl` command and a first-run welcome screen
