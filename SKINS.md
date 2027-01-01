# Making a skin

Edit your skin in the launcher, let Claude make it, or edit one file by hand. A skin is one `.cclskin` file that holds its settings and its pictures, and nothing in it is ever run.

Your skins live in `~/.claude/launcher/skins/` (on Windows, `%USERPROFILE%\.claude\launcher\skins\`).

## Edit in the launcher

Press Ctrl+O, go to **Skin** and pick **Make a new skin**. Choose where to start (your current skin, Synthwave, Bubblegum Light, Bubblegum Dark, Voyage, Medieval or Blank), type a name and the editor opens. Sections sit on the left, fields in the middle and a live preview on the right. The preview shows at 120 columns or more, and `p` turns it on below that.

| Key | What it does |
| --- | --- |
| Up, Down | Move |
| Tab, Shift+Tab, Left, Right | Switch between sections and fields |
| Enter | Edit the selected field |
| Space | Flip a switch |
| Left, Right on a number | Step it down or up |
| Enter on a picture field | Type the path of a PNG, Tab completes it |
| `n`, `c`, Del in Scene layers | Add, copy or remove a layer |
| Alt+Up, Alt+Down in Scene layers | Move a layer in the stack |
| Ctrl+S | Save |
| Esc | Leave. With changes it asks to save, discard or keep editing |

After a save the launcher asks if you want to use the skin now. The file lands in your skins folder like any other.

## The easy way, with Claude

Start `claude-launcher`, press Ctrl+O, open **Skin** and pick **Have Claude make a skin for you**. The launcher adds the skill `ccl:create-ccl-skin` to Claude and offers to open a chat named **CCL Skin Creation**. Press Enter and Claude asks nine short questions about the vibe, colors, backdrop, title, greeting, tab marks, terminal look, pop-ups and name. It takes pictures you already have (a path). If you have none, it offers to draw small ones in pixel art, such as a logo or the picture in a pop-up, and only does that when you say yes. The backdrop comes from the built-in layers. Then it builds the skin, checks it and tells you how to pick it. Say "you decide" to any question and Claude picks something on theme. A skill you wrote yourself under that name is only replaced when you say so.

## By hand

### 1. Create a skin

```bash
claude-launcher skin new my-skin
```

This writes a plain skin with the Synthwave colors and a drawn scene to `~/.claude/launcher/skins/my-skin.cclskin`. Names may use letters, digits, `-` and `_`, up to 40 characters.

To edit it, unpack it into a folder and pack it again.

```bash
claude-launcher skin unpack my-skin
claude-launcher skin pack <folder>
```

`unpack` writes a folder with `skin.toml` (a comment on every key) and the PNG pictures. `pack` turns a folder back into `<name>.cclskin`. Add `--force` to either command to replace what is already there. Then switch to it.

`claude-launcher skin draw <file.txt>` makes a small picture without a paint program. Write a letter for each color, such as `a = #FF8A3D`, then an empty line, then rows of those letters. A dot is a clear pixel and an empty line starts the next frame. It writes the PNG next to the file, and a large copy to look at.

```bash
claude-launcher skin use my-skin
```

### 2. Change one color

Open `skin.toml` and change a color. For example, make the selected row in the chat list green.

```toml
[colors]
highlight_bg = "#1B4A2B"
```

Colors are written as `"#RRGGBB"` in quotes. Every key is optional. A key you delete falls back to the default, and a bad value is replaced by the default instead of crashing the launcher.

### 3. Swap the logo

Replace `logo.png` with your own picture, or point `file` at another PNG in the same folder.

```toml
[logo]
file = "my-logo.png"
size = 12
tint = "none"
```

The PNG can be any size. It is shrunk to fit `size` pixels on its longest side (1 to 20). `tint = "neon"` paints it with the neon gradient from `[colors]` and `tint = "none"` keeps its own colors. Transparent pixels stay transparent.

### 4. Add an image layer with animation frames

The scene is a stack of layers drawn in order, back to front. Add an `image` layer to the end of `skin.toml`, after the layer you want it to sit in front of.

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

Two color keys sit on the built-in layers. A `meteors` layer takes `trail`, the color the tail of each meteor fades to. A `mountains` layer takes `shade`, the color the mountain body darkens to near its base.

The layer types that need no picture are `sky`, `stars`, `meteors`, `sun`, `mountains`, `horizon`, `grid` and `title`. The comments of an unpacked `skin.toml` show what each one takes.

## More sections

Every section is optional and falls back to the defaults.

### `[text]` for the title and the greetings

`title` is the big title, one or two lines of up to 24 letters. `title_image` shows a PNG instead of it. `brand` is the small signature next to the logo, up to 10 letters. The four greetings change with the time of day, and `{name}` becomes your name.

```toml
[text]
title = "NIGHT\nHARBOR"
brand = "by Sam"
greeting_morning = "good morning, {name}"
greeting_afternoon = "good afternoon, {name}"
greeting_evening = "good evening, {name}"
greeting_night = "still up, {name}?"
```

`image` in `[header]` puts a PNG at the top of Home instead of the small scene, and `horizon` in `[scene]` (0 to 1) sets where the sky ends and the floor starts.

### `[notifications]` for the messages at the top right

Give the pop-ups their own look. `background`, `text` and `dim` color the card. `done`, `problem` and `attention` color the frame and the title of each kind, and `attention` is a gradient. A color you leave out follows `[colors]`.

`corners` takes four characters. `top`, `bottom` and `sides` take a pattern that repeats. `picture` is a small PNG on the left, up to 16x12 pixels, and it may stand over the frame. Put several frames side by side and set `picture_frames` to make it move. The skin editor in Ctrl+O shows all of this live under **Pop-ups**. `attention` in `[glyphs]` is the mark in front of a message that needs you.

```toml
[notifications]
background = "#123A52"
text = "#E6F0FA"
attention = ["#F2B84B", "#8CD3E6"]
corners = ["●", "●", "●", "●"]
top = ["╾", "╼"]
bottom = ["≈", "~"]
sides = ["│"]
picture = "ship.png"
picture_frames = 2
```

### `[tab]` for the tab status marks

The marks put before the chat name in the terminal tab title. `working`, `your_turn`, `approval`, `question` and `error` are short text (24 characters at most). `separator` sits between the mark and the name, and `progress = true` shows the Windows Terminal progress ring.

```toml
[tab]
working = "~"
your_turn = "!"
separator = " "
progress = true
```

### `[companion]` for the creature on Home

A small creature that shows what your chats are doing. The editor in Ctrl+O does not have it, so write it by hand. `name` is up to 16 characters. `awake`, `asleep` and `happy` are one face each, `working` and `needs_you` are lists of up to 8 faces that play one after the other. A face is up to 12 characters. Give every face the same width so nothing moves around it.

```toml
[companion]
name = "Dot"
awake = "(o.o) "
asleep = "(-.-)z"
happy = "(^.^) "
working = ["(o.o)_", "(o.o)-"]
needs_you = ["(O.O)!", "(O.O) "]
```

### `[glyphs]` for the characters the picker draws

Single characters such as `pointer`, `bar`, `scrollbar`, `prompt`, `detail`, `marker`, `separator`, `ok`, `fail`, `error`, `rule`, `fill`, `empty`, `next`, `success`, `up`, `down`, `star`, `folder` and `attention`. `star` marks a favorite and `folder` marks a folder row in the directory view. `shade_light`, `shade_medium` and `shade_dark` are the three shades before a details heading, and `switch_on`, `switch_off` and `switch_half` draw the settings switches. `spinner` is a list of one-character frames for the sync spinner in the intro. ASCII mode keeps its own glyphs.

### `[intro]` and `[outro]` for the opening and goodbye animations

Both take `enabled` (they also need the global animations switch) and `speed` (0.5 to 2, where 1 is the usual pace).

`[intro.texts]` sets `prompt`, `loading`, `ready` and `empty`. Write `{count}` in `ready` to show the number of chats. `[intro.colors]` sets `status` (two colors), `greeting` (two to four colors) and `prompt` (two colors, the resting color and the glow).

`[outro.texts]` sets `resuming` and `new_chat`, the labels shown above the chat title or folder when you leave the picker.

```toml
[intro.texts]
loading = "Warming up"
ready = "{count} chats ready"

[intro.colors]
greeting = ["#FF4FD8", "#6C5CE7", "#00E5FF"]
```

### `[terminal]` for the profile and for chats

The Windows Terminal profile uses every key here, on Windows only and only when **Show in the Windows Terminal menu** is on in Ctrl+O. Keys are `icon` and `background` (PNGs), `background_opacity` (0 to 1), `opacity` (0 to 100), `acrylic`, `font` and `font_size`. `[terminal.scheme]` sets a color scheme with `background`, `foreground`, `cursor`, `selection` and the 16 ANSI colors from `black` to `bright_white`. Missing scheme colors are derived from the skin colors.

The `background` picture and the scheme colors also show behind every chat the launcher starts, in any terminal and tab, on any system. `background_opacity` sets how strong the picture is. **Show the skin in chats** in Ctrl+O turns this off. Chat history scrolls into the terminal's own scroll-back, plain and without the picture.

Every other key, with its range, is listed in the `reference.md` that the `ccl:create-ccl-skin` skill carries, and in the comments of an unpacked `skin.toml`.

## Check the skin

```bash
claude-launcher skin check my-skin
```

The report lists each image with its size and frames, shows a small preview in truecolor, 256 and 16 colors, and warns about mistakes such as an unknown key, a picture larger than the screen, or title letters the pixel font cannot draw. It takes a skin name, a folder or a `.cclskin` path. It exits with a non-zero code when the skin cannot load, so you can use it in scripts and CI.

## Pick it in the settings panel

Start `claude-launcher` and press Ctrl+O. Under **Skin**, move to `my-skin` and press Enter. The skin is applied live and saved to `~/.claude/launcher/settings.toml`. To try a skin for one run only, set `CLAUDE_LAUNCHER_SKIN=my-skin`.

If a skin is broken, the panel lists it with the reason, and the launcher falls back to the built-in default.

## Built-in skins

`synthwave` (the default), `bubblegum` (Bubblegum Light), `bubblegum-dark`, `voyage` and `medieval` come with the launcher. A skin of yours with one of these names replaces the built-in one.

## Limits

| Limit | Value |
| --- | --- |
| Size of one `.cclskin` file | 48 MB (soft limit, a bigger file still works but gives a warning and loads slower) |
| Size of one image | 2048 x 2048 pixels |
| Size of one image on disk | 8 MB |
| Layers in a skin | 32 (layers past the 32nd are dropped, with a warning in `skin check`) |
| Animation frames in one image | 64 |
| Decoded pixels in a whole skin | 64 MB |
| Logo size | 1 to 20 pixels on the longest side |
| File paths | Must stay inside the skin folder, no `..` and no absolute paths |

Images over the size limits are refused with a message that says what size to use.
