# Changelog

## 1.1.0
- The launcher now recognizes its own `ccl`, including the one from `npm i -g`, and Ctrl+O can turn just that alias off and keep it off after updates
- An update prompt with Update, Read changelog, Later and Skip
- What's new shows after updating and from F1
- An Updates section in Ctrl+O with Check now and an auto-check switch
- Unicode borders and letters like ğ now show when Windows Terminal is opened from the Run box or Start
- A skin editor in Ctrl+O, Skins with a live preview, so you can make a skin without leaving the launcher
- Have Claude make a skin for you from a short chat in Ctrl+O, Skins
- A skin is now one `.cclskin` file with `skin new`, `unpack`, `pack` and `use`
- Skins can set the tab marks, glyphs, intro and goodbye text, terminal look, meteor trails and mountain shade
- Bubblegum and voyage join synthwave as built-in skins
- Chats run inside the launcher with the skin's picture and terminal colors behind them in any terminal, switched in Ctrl+O, Skin behind chats
- The skin picture now shows behind the chat list in any terminal too
- The shortcut bar keeps every shortcut and slides sideways when the window is too narrow

## 1.0.2
- `ccl update` checks for the newest release and updates in the way you installed
- `ccl reset` clears settings, cache and hooks, and can keep your skins
- A rewritten README

## 1.0.1
- `claude-launcher uninstall` lists what the launcher set up and removes it after you confirm

## 1.0.0
- The launcher is rewritten in Rust
- Easy install with npm, one-liners, the `ccl` command and a first-run welcome screen
