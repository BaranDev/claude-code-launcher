"""Renders the intro animation to assets/demo.gif for the README. Needs Pillow."""
import importlib.util
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("launcher", os.path.join(ROOT, "claude_launcher.py"))
launcher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(launcher)

COLS, ROWS, CW, CH, FPS = 112, 32, 8, 16, 15
FONTS = [r"C:\Windows\Fonts\CascadiaMono.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
font = ImageFont.truetype(next(f for f in FONTS if os.path.exists(f)), 13)
SEXTANT_BITS = {launcher.sextant(v): v for v in range(64)}


def render(px, overlay):
    im = Image.new("RGB", (COLS, ROWS * 2))
    im.putdata([c for row in px for c in row])
    im = im.resize((COLS * CW, ROWS * CH), Image.NEAREST)
    d = ImageDraw.Draw(im)
    for (r, x), (ch, color) in overlay.items():
        top, bottom = px[2 * r][x], px[2 * r + 1][x]
        x0, y0 = x * CW, r * CH
        d.rectangle([x0, y0, x0 + CW - 1, y0 + CH - 1], fill=launcher.mix(launcher.mix(top, bottom, 0.5), (0, 0, 0), 0.5))
        bits = SEXTANT_BITS.get(ch)
        if bits is None:
            d.text((x0, y0), ch, font=font, fill=color)
            continue
        for k in range(6):
            if bits >> k & 1:
                sx, sy = x0 + (k % 2) * CW // 2, y0 + (k // 2) * CH // 3
                d.rectangle([sx, sy, sx + CW // 2 - 1, sy + CH // 3 - 1], fill=color)
    return im


def main():
    scene, greet, status = launcher.Scene(COLS, ROWS), "good evening, Baran", "◆ 42 chats ready"
    frames = [render(*launcher.intro_frame(scene, i / FPS, 0.0, greet, status)) for i in range(int(4.6 * FPS))]
    frames += [render(*launcher.intro_frame(scene, 4.6 + i / FPS, i / FPS / 0.9, greet, status)) for i in range(int(0.9 * FPS))]
    out = os.path.join(ROOT, "assets", "demo.gif")
    frames[0].save(out, save_all=True, append_images=frames[1:], duration=1000 // FPS, loop=0, optimize=True)
    print(out, os.path.getsize(out) // 1024, "KB")


if __name__ == "__main__":
    sys.exit(main())
