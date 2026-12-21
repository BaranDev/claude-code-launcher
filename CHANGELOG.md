# Changelog

## 1.1.5
### New
- The chat screen draws in about half the time, so your computer works less while Claude writes
- An open chat that is waiting for you wakes your computer up less often
- When the bottom bar slides, barandev stays in place on the left and only the shortcuts move

## 1.1.4
### Fixes
- Pictures cached by older versions are now cleared, so the cache folder no longer grows with every update
- Running your own build with `cargo run` no longer takes the tab status over from your installed launcher
### Safety
- Each platform package on npm now has a README that says what is inside and how to check its signature

## 1.1.3
### New
- A fresh README with pictures of every view, skin and intro
- Report a bug or request a feature from Ctrl+O, with the form filled in for you
- Reporting a bug also opens your log in your text editor, so you can read it before sending
- Press `Ctrl+L` to watch the intro again
- What's new in Ctrl+O now lists every version
- The Windows Terminal profile is now called Claude Launcher
### Fixes
- On Windows, Report a bug now opens the whole form instead of a cut off link
### Safety
- Release binaries now carry a signed record of how they were built, check one with `gh attestation verify`
- Dependencies are checked for known security problems on every change to a release branch
- The code is scanned for security bugs with CodeQL
- A clear security policy says how to report a problem and what happens next
- The README explains what the launcher reads, writes and sends
### Keys
- `Ctrl+L` play the intro again (chat list)

## 1.1.2
### Highlights
- **Every chat shows in the list now**, not only the newest 50
- **Favorites and groups** keep the chats you care about at the top
### New
- Star a chat or group with `Ctrl+F` and it stays at the top
- Press `Ctrl+G` to pick chats with `Enter`, then `Ctrl+G` again to put them in a group
- Rename a group with `Ctrl+R` or remove it with `Ctrl+X`, and its chats stay in the list
- Switch between the All Chats and Folder View tabs with `Ctrl+D`
- Choose how many chats each page shows in `Ctrl+O`
- Report a bug from `Ctrl+O` with your recent log filled in for you
- The first start after the update reads your chats once and stays quick after that
- Updates are checked every 3 hours
- Press `Ctrl+K` on any screen to see every action you can take there
- What's new groups each update into sections and highlights the new keys
### Fixes
- The terminal tab is titled Claude Launcher while the launcher is open, and gets its own title back when you leave
### Keys
- `Ctrl+F` favorite a chat or group (chat list)
- `Ctrl+G` pick chats for a group, then press it again to group them (chat list)
- `Ctrl+R` rename a chat or group (chat list)
- `Ctrl+X` remove a group (group row)
- `Ctrl+D` switch between All Chats and Folder View (chat list)
- `Enter` open or close a group or folder (group and folder rows)
- `Ctrl+K` show every action you can take (every screen)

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
