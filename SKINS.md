# Making a skin

A skin is a folder with one file, `skin.toml`, and the PNG pictures it points to. Skins are plain data: nothing in a skin is ever run. This guide takes you from a copy of the default skin to your own scene in six steps.

Your skins live in `~/.claude/launcher/skins/<name>/` (on Windows, `%USERPROFILE%\.claude\launcher\skins\<name>\`).

## 1. Create a skin

```bash
claude-launcher skin new my-skin
```

This writes the default skin ("synthwave") to `~/.claude/launcher/skins/my-skin.cclskin`, one file holding its settings and its `logo.png`. To edit it by hand, run `claude-launcher skin unpack my-skin` for a folder with `skin.toml` (a comment on every key) and the pictures, then `claude-launcher skin pack <folder>` to pack it again. Use `claude-launcher skin use my-skin` to switch to it. Names may use letters, digits, `-` and `_`, up to 40 characters.

## 2. Change one color

Open `skin.toml` and change a color. For example, make the selected row in the chat list green:

```toml
[colors]
highlight_bg = "#1B4A2B"
```

Colors are written as `"#RRGGBB"` in quotes. Every key is optional: a key you delete falls back to the default, and a bad value is replaced by the default instead of crashing the launcher.

## 3. Swap the logo

Replace `logo.png` with your own picture, or point `file` at another PNG in the same folder:

```toml
[logo]
file = "my-logo.png"
size = 12
tint = "none"
```

The PNG can be any size: it is shrunk to fit `size` pixels on its longest side (1 to 20). `tint = "neon"` paints it with the neon gradient from `[colors]`, `tint = "none"` keeps its own colors. Transparent pixels stay transparent.

## 4. Add an image layer with animation frames

The scene is a stack of layers drawn in order, back to front. Add an `image` layer to the end of `skin.toml`, after the layer you want it to sit in front of:

```toml
[[layer]]
type = "image"
file = "ship.png"
anchor = "bottom-left"
offset = [2, 0]
scale = "pixel"
frames = 4
fps = 8
```

- `file` is a PNG in the skin folder.
- `anchor` is one of `top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom`, `bottom-right`, and `offset` is a distance in pixels from it as `[x, y]`.
- `scale` is `"pixel"` (one PNG pixel per screen pixel), `"fit"`, `"fill"` or a number such as `2.0`. Pixel art stays crisp because scaling never smooths.
- `frames` is the number of animation frames placed side by side in the PNG, all the same width. `1` is a still picture. `fps` is how fast they play.
- `scroll = [x, y]` makes the picture drift in pixels per second, and `parallax` (0 to 1) sets how much it follows the camera in the closing animation.

Transparent pixels show the layer underneath, and partly transparent pixels blend. The launcher converts the PNG for your terminal (full color, 256 colors or 16) and keeps the result in `~/.claude/launcher/cache/`, so later starts are fast.

A scene made only of `image` layers works too. Delete the built-in layers you do not want.

## 5. Check the skin

```bash
claude-launcher skin check my-skin
```

The report lists each image with its size and frames, shows a small preview in truecolor, 256 and 16 colors, and warns about mistakes such as an unknown key, a picture larger than the screen, or title letters the pixel font cannot draw. It exits with a non-zero code when the skin cannot load, so you can use it in scripts and CI.

## 6. Pick it in the settings panel

Start `claude-launcher` and press Ctrl+O. Under **Skins**, move to `my-skin` and press Enter. The skin is applied live and saved to `~/.claude/launcher/settings.toml`. To try a skin for one run only, set `CLAUDE_LAUNCHER_SKIN=my-skin`.

If a skin is broken, the panel lists it with the reason, and the launcher falls back to the built-in default.

## Limits

| Limit | Value |
| --- | --- |
| Size of one image | 2048 x 2048 pixels |
| Size of one image on disk | 8 MB |
| Layers in a skin | 32 (layers past the 32nd are dropped, with a warning in `skin check`) |
| Animation frames in one image | 64 |
| Decoded pixels in a whole skin | 64 MB |
| Logo size | 1 to 20 pixels on the longest side |
| File paths | Must stay inside the skin folder: no `..`, no absolute paths |

Images over the size limits are refused with a message that says what size to use.
