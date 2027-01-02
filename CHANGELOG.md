# Changelog

## 1.2.11
### Highlights
- **Starts on every Windows PC.** The launcher no longer needs the Visual C++ runtime, which a fresh Windows does not have
- **Transfer leaves out more keys.** Short keys in the headers of your MCP servers stay out of the file too. A Transfer file you made before can still hold one, so make a new one
### Fixes
- A special space, like one copied from a web page, no longer closes the launcher when it lands in the search
- After `/clear` or `/resume` in a tab, the launcher follows the new chat when you switch accounts or open it from the list
- Opening a Transfer file in your second account keeps your groups, favorites and saved tabs
- Transfer files with long file names and letters like `ş` open again
- Search all chats finds `İstanbul` when you type `istanbul`
- A chat stays in the list when its file could not be read for a moment, and keeps the name you gave it
- Deleting works when your chats are on another drive, and when a deleted chat came back
- The work of subagents moves along when a chat goes on in another account
- Accounts and auto switch work when you start the launcher from a chat of your second account
- The warning about chats Claude deletes soon stays for your other accounts, and old backups are cleaned up in all of them
- A delete or create question stays until you answer it
- You can click the tab bar while a chat that ended is shown
- Selecting text in a chat works when you let go of the mouse outside of it
- Copying a very long answer works
- Pasting over a slow connection no longer blocks the `F2` keys
- The skin editor takes letters typed with `AltGr`, shows the layers of the default scene and accepts PNGs with any file name
- Colors you set for the terminal show, and the missing ones come from your skin
- Title lines of a skin are cut after 24 letters
- Older Claude models show their right name
- Updating with `npx` works behind a proxy, and a second yes no longer shows an error
- The installer keeps your own `ccl` script and your PowerShell settings
- Uninstall tells you when it could not remove the tab status from your Claude settings
- Folders with a curly apostrophe in the name, very narrow terminals and skills after a Homebrew update on Linux work

## 1.2.10
### Highlights
- **Switch accounts and keep everything.** Every chat now shows in every account, and the one you open goes on with the account that is open. Your status line, permissions, hooks, plugins, skills, rules, MCP servers and trusted folders can come along too. The launcher asks once for each account, and your logins stay apart
### New
- Changes you make to your Claude setup in your first account follow when you switch. What you changed in the other account stays
- Your groups, favorites and saved tabs show in every account too
- The launcher opens with the account you picked last
- The message about a full account comes at 99%, or at any percentage you choose. It opens Accounts with the limits of all of them
- **Auto switch** has its own row in Accounts. When your account is full, a message counts down 5 seconds and opens the next one. Click it to stop, and it stays off until you turn it on again. It is experimental and off by default
- Choose your main account. It goes first when another one is at its limit
- Rename your accounts
- Home shows the name and email of the open account
- Switch accounts from the terminal with `ccl account switch`
- New skill `ccl:switch-accounts`. Ask Claude to switch accounts for you
- The skin editor has a page for pop-ups, with a live preview
- Claude can draw small pictures for your skin and dress its pop-ups. It asks you first
- A privacy page shows what the launcher reads, keeps and sends. Open it in `Ctrl+O` under **Privacy**
### Keys
- `F2` then `C` switch to the next account (Agent manager mode)
- `S` share your Claude setup with an account, or stop (Accounts)
- `M` set your main account (Accounts)
- `R` rename an account (Accounts)
- `F` always use this account for new chats in the folder shown at the top (Accounts)
### Fixes
- Claude no longer asks again if you trust a folder after you switch accounts, once you share your setup
- Report a bug no longer puts your log into the GitHub form. It opens in your text editor, and you choose what to paste
- Accounts warns you when a folder uses an account that is not signed in
- Clearer words in Accounts, Skills, Transfer and Keep chats

## 1.2.9
### Highlights
- **Switch accounts and keep all your chats.** Every chat now shows in every account, and the one you open goes on with the account that is open
### New
- Your groups, favorites and saved tabs show in every account too
- The launcher opens with the account you picked last
- The message about a full account comes at 99%, or at any percentage you choose. It opens Accounts with the limits of all of them
- **Auto switch** has its own row in Accounts. When your account is full, a message counts down 5 seconds and opens the next one. Click it to stop, and it stays off until you turn it on again. It is experimental and off by default
- Choose your main account. It goes first when another one is at its limit
- Rename your accounts
- Home shows the name and email of the open account
- Switch accounts from the terminal with `ccl account switch`
- New skill `ccl:switch-accounts`. Ask Claude to switch accounts for you
- The skin editor has a page for pop-ups, with a live preview
- Claude can draw small pictures for your skin and dress its pop-ups. It asks you first
- A privacy page shows what the launcher reads, keeps and sends. Open it in `Ctrl+O` under **Privacy**
### Keys
- `F2` then `C` switch to the next account (Agent manager mode)
- `M` set your main account (Accounts)
- `R` rename an account (Accounts)
- `F` always use this account for new chats in the folder shown at the top (Accounts)
### Fixes
- Report a bug no longer puts your log into the GitHub form. It opens in your text editor, and you choose what to paste
- Accounts warns you when a folder uses an account that is not signed in
- Clearer words in Accounts, Skills, Transfer and Keep chats

## 1.2.8
### Highlights
- **Switch between your work and home accounts while your chats keep running.** You sign in right inside the launcher
- **Every built-in skin has its own pop-ups**, with a matching frame and a small moving picture
### New
- Not signed in to Claude? Sign in without leaving the launcher
- See which email each account uses
- A new account can copy your settings from Main or start with its own
- When an account reaches its usage limit, a pop-up offers the next one. Click it to switch
- The launcher can also switch by itself, at the percentage you choose. This is experimental and off by default
- Skins you make can have their own pop-ups too
### Keys
- `Ctrl+O` settings, accounts, skills and transfer (chat list)
- `Ctrl+E` actions for the selected chat (Agent manager mode)
- `F2` then `C` answer the pop-up that offers another account (Agent manager mode)
### Fixes
- Signing in to a second account no longer signs you out of the first one
- Claude deleted old chats in your other accounts, even when you keep them longer in Main. The launcher now asks once if you want to keep those too
- New chats no longer get a strange name from text you never typed
- Files left behind by older updates are now removed

## 1.2.7
### Highlights
- **Claude deletes chats you have not used for 30 days.** The launcher asks once and keeps them for 10 years if you want
- **Your 5 hour and 7 day limits show at the top**, with the time they reset. Turn them off in `Ctrl+O` if you like
- **Agent manager mode** runs many chats at once in one window. It is on by default. Want the classic look? Turn it off in `Ctrl+O`
- **Open the same chats again with one key.** Save all your open tabs with a name, and `Enter` brings them back in the same order and side by side
- **New pixel art for every skin**, plus two new ones. Medieval has a castle, knights and a dragon. Bubblegum Dark is night in the candy kingdom, easy on the eyes
### New
- Home tells you when your Claude is outdated and updates it for you. The launcher needs Claude 2.1.335 or newer
- Started in the terminal of a code editor or in the old Windows console? The launcher offers to open in a better terminal, such as Windows Terminal
- A chat that is about to go says Gets auto-deleted in 5 days, in the list and in its details
- `Ctrl+O` shows how long chats are kept, and you can raise it any time
- Delete a chat with `Ctrl+X` and bring it back within 30 days
- See deleted chats with `Ctrl+T`, also the ones Claude removed, with everything you typed in them
- When a project folder moved, type where it is now and all its chats open there
- A chat you sent to the background shows once, and keeps its star and group
- If you are not logged in to Claude, the launcher tells you what to do
- When your Claude login is about to end, a pop-up tells you once a day, starting 7 days before
- A new version is also offered after you close a chat, not only at the start
- Updates install behind the scenes while your chats keep working. When they are done, restart with one key and the same chats open again
- You can install the launcher from Homebrew, Scoop, Chocolatey or Cargo too, and winget is coming soon. `ccl update` shows the right command for each
- Every menu has the same look, plain words and a short explanation for each choice
- Click any key or menu row you see on the screen
- Type a folder and the launcher suggests the rest, `Tab` fills it in
- Messages slide in at the top right and leave after 3 seconds
- A new logo, a chat bubble cat that winks. With the Synthwave skin you see it on the tab in Windows Terminal
- The launcher fills the window to its edges
- Synthwave now shows its picture behind your chats too
- Bubblegum is now called Bubblegum Light
- The README is short now, and a new guide has every detail
- Read the README in Turkish, Chinese, Japanese, Korean or Spanish
- Skins load faster and use less memory
- The skill that makes skins is now called `ccl:create-ccl-skin`. If you have the older `ccl-skin`, the launcher asks before it updates it, and you can keep yours
### Agent manager mode
- A short card shows you how it works after the update, with a one minute tutorial video. Find the video again in `Ctrl+O`
- Open chats in tabs. They keep working while you look at another one
- `Ctrl+Enter` opens a chat in a tab and you stay on Home, so you can open several in a row
- Saved tabs is a view next to By folder. `Ctrl+R` gives saved tabs another name, `Ctrl+X` removes them and keeps the chats
- When you open saved tabs, chats that are open already or work in the background are not started twice
- See up to four chats side by side
- A pop-up with a sound tells you when a chat needs you or is done, click it to go there
- Close the launcher and your chats can keep working in the background
- When your open chats do not fit in the tab row, a counter such as `+3` shows how many are hidden. It gets a mark when one of them is done or needs you. Click it to see them all
- Tab names stay long enough to read when many chats are open
- Undo what Claude did to your files. Go back to before any message, and undo the undo
- Read a whole chat as one page, and search every word in every chat
- Save a chat as a document, or continue it in a new chat or on a copy of your files
- See every skill Claude has, and add `ccl:create-ccl-skin` and `ccl:search-chats` from the launcher
- Transfer your chats, saved tabs, skills and settings to another computer in one file. Your login stays out
- Keep work and home accounts apart, each with its own chats and settings
- Vex, a small companion, shows what your chats are doing
- The top of Home shows how much space your chats take
### Keys
- `Ctrl+X` delete the chat, or remove the group on a group row (chat list)
- `Ctrl+T` show deleted chats (chat list)
- `Ctrl+E` everything you can do with a chat (Agent manager mode)
- `Alt+1` to `Alt+9` go to a chat, `Alt+0` goes Home (Agent manager mode)
- `F2` menu for tabs and side by side (Agent manager mode)
- `F2` then `L` list all your open chats (Agent manager mode)
- `Ctrl+S` save your open tabs with a name (Agent manager mode)
- `F2` then `A` save your open tabs while you are in a chat (Agent manager mode)
- `Ctrl+Enter` open a chat in a tab and stay on Home (Agent manager mode)
- `Ctrl+J` the same, for terminals that send `Ctrl+Enter` as `Enter` (Agent manager mode)
- `Ctrl+D` also goes to Saved tabs (Agent manager mode)
### Fixes
- The weekly limit shows its reset time again when it resets in the next year
- Reset times at the top are no longer cut off in narrow windows
- The first start with `npx` goes past the welcome screen on Windows, and installs `ccl` on every system
- Chats no longer start with a Settings Warning when your Claude is an older version
- The messages you send now have the color of your skin behind them, not a black or gray bar
- Gray text in chats is easy to read on light skins
- With no chats yet, `Enter` starts your first one in the folder you opened the launcher from
- Going Home before you type in your first chat no longer shows an empty screen where `Enter` does nothing
- The tab row on Home shows the right chats as soon as you come back
- The `F2` keys no longer disappear in a normal sized window when Vex is on
- You can update the launcher again from the same window without an error
- Updating also works from the Claude Launcher profile in Windows Terminal when you installed with npm
- Clicking after `F2` no longer turns the next letter you type into a command
- Home tells you when a chat in the background starts waiting for you
- `Enter` on Home goes to the chat that is already open, also when you only just started it
- `F2` then `N` visits every chat that waits for you
- A long chat name no longer hides that the chat waits for your answer
- The counter of hidden chats stays visible in narrow windows
- Clicks land on the right tab when a chat name has emoji in it
- On Linux, chats keep their tab status after an update, and broken entries from older updates are repaired
- `ccl update` tells you when the update did not work, and why
- The one-line install for macOS and Linux leaves your own `ccl` command alone
- A chat you stopped in the background opens again
- After an update, chats side by side come back in the order you had them
- Your groups show right after you open a transfer file
- `ccl uninstall` also cleans the folders of your other accounts. The chats and logins in them stay
- `ccl reset` keeps your groups
- Undo copies go away after 14 days, also for projects you stopped using, and leave out downloaded packages such as `node_modules`
- Files that a transfer replaced are kept for 30 days, not forever
### Safety
- Transfer files are checked more strictly before the launcher uses anything in them
- Claude and npm always start from where you installed them, never from the project folder you are in
- On Linux and macOS, only you can read the launcher's own files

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
