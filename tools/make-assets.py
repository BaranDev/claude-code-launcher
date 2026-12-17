import os, random
from PIL import Image, ImageDraw, ImageFilter
D = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")

def lerp(a, b, t): return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))

W, H = 1920, 1080
img = Image.new("RGB", (W, H), (20, 16, 34))
d = ImageDraw.Draw(img)
hz = int(H * 0.62)
for y in range(hz):
    d.line([(0, y), (W, y)], fill=lerp((14, 11, 26), (46, 22, 62), y / hz))
random.seed(7)
for _ in range(140):
    x, y = random.randrange(W), random.randrange(int(hz * 0.8))
    c = random.choice([(54, 249, 246), (255, 126, 219), (232, 227, 245)])
    d.point((x, y), fill=lerp((20, 16, 34), c, random.uniform(0.3, 0.9)))
cx, cy, r = W // 2, hz - 30, 230
sun = Image.new("RGB", (W, H)); sd = ImageDraw.Draw(sun)
mask = Image.new("L", (W, H), 0); md = ImageDraw.Draw(mask)
for y in range(cy - r, cy + r):
    sd.line([(cx - r, y), (cx + r, y)], fill=lerp((254, 222, 93), (255, 42, 109), (y - (cy - r)) / (2 * r)))
md.ellipse([cx - r, cy - r, cx + r, cy + r], fill=255)
for i in range(7):
    yy = cy - 20 + i * 26
    md.rectangle([0, yy, W, yy + 4 + i * 2], fill=0)
md.rectangle([0, hz, W, H], fill=0)
glow = mask.filter(ImageFilter.GaussianBlur(60)).point(lambda v: int(v * 0.55))
img.paste((255, 42, 109), (0, 0), glow)
img.paste(sun, (0, 0), mask)
d = ImageDraw.Draw(img)
for y in range(hz, H):
    d.line([(0, y), (W, y)], fill=lerp((30, 14, 44), (12, 9, 22), (y - hz) / (H - hz)))
grid = Image.new("RGB", (W, H), (0, 0, 0)); gd = ImageDraw.Draw(grid)
for i in range(-30, 31):
    gd.line([(cx + i * 18, hz), (cx + i * 260, H)], fill=(185, 103, 255), width=2)
for k in range(1, 22):
    y = hz + int((H - hz) * (k / 21) ** 2.2)
    gd.line([(0, y), (W, y)], fill=(255, 42, 109), width=2)
gmask = grid.convert("L").point(lambda v: 200 if v else 0)
img.paste(grid, (0, 0), gmask.filter(ImageFilter.GaussianBlur(1)))
d.line([(0, hz), (W, hz)], fill=(54, 249, 246), width=3)
img.save(os.path.join(D, "bg.png"))

S = 256
ic = Image.new("RGBA", (S, S), (0, 0, 0, 0)); idr = ImageDraw.Draw(ic)
idr.rounded_rectangle([8, 8, S - 8, S - 8], 48, fill=(26, 21, 40, 255), outline=(255, 42, 109, 255), width=10)
pts = [(70, 80), (128, 128), (70, 176)]
idr.line(pts, fill=(54, 249, 246, 255), width=22, joint="curve")
idr.line([(140, 180), (196, 180)], fill=(255, 126, 219, 255), width=22)
ic.save(os.path.join(D, "icon.png"))


import math, struct, wave
SR = 44100
def ping(path, notes, vol=0.3, echo=0.28, delay=0.14):
    out = []
    for f, start, dur in notes:
        a, n = int(SR * start), int(SR * dur)
        out.extend([0.0] * max(0, a + n - len(out)))
        for i in range(n):
            t = i / SR
            ph = 2 * math.pi * f * t
            s = (2 / math.pi) * math.asin(math.sin(ph)) + 0.25 * math.sin(ph * 2.01) + 0.12 * math.sin(ph * 3.0)
            env = min(1, i / (SR * 0.004)) * math.exp(-5 * i / n)
            out[a + i] += s * env * vol
    d = int(SR * delay)
    out.extend([0.0] * d * 3)
    for i in range(d, len(out)):
        out[i] += out[i - d] * echo
    with wave.open(path, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v)) * 32767)) for v in out))
ping(os.path.join(D, "ask.wav"), [(659.3, 0.0, 0.22), (987.8, 0.09, 0.45)])
