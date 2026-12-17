import collections
import ctypes
import datetime as dt
import functools
import getpass
import glob
import json
import math
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import textwrap
import threading
import time

WINDOWS = os.name == "nt"
if WINDOWS:
    import msvcrt
else:
    import select
    import termios
    import tty

NAME = os.environ.get("CLAUDE_LAUNCHER_NAME") or getpass.getuser()
LIMIT = 50
CLAUDE = os.path.join(os.path.expanduser("~"), ".claude")
PREVIEWS = os.path.join(tempfile.gettempdir(), "claude-launcher-" + getpass.getuser())
FZF = shutil.which("fzf") or shutil.which(r"C:\Program Files\fzf\bin\fzf.exe")
STILL = os.path.join(CLAUDE, "launcher-animations-off")
FZF_HELP = "needs fzf 0.63 or newer: https://junegunn.github.io/fzf/installation/"


def detect_colors():
    forced = os.environ.get("CLAUDE_LAUNCHER_COLORS", "")
    if forced in ("truecolor", "256", "16"):
        return forced
    term, program = os.environ.get("TERM", ""), os.environ.get("TERM_PROGRAM", "")
    if WINDOWS or os.environ.get("COLORTERM") in ("truecolor", "24bit") or os.environ.get("WT_SESSION"):
        return "truecolor"
    if program in ("vscode", "iTerm.app", "WezTerm") or any(t in term for t in ("direct", "kitty", "alacritty", "ghostty")):
        return "truecolor"
    return "256" if "256" in term else "16"


def detect_unicode():
    forced = os.environ.get("CLAUDE_LAUNCHER_ASCII", "")
    if forced:
        return forced == "0"
    if WINDOWS:
        return bool(os.environ.get("WT_SESSION") or os.environ.get("TERM_PROGRAM"))
    locale = os.environ.get("LC_ALL") or os.environ.get("LC_CTYPE") or os.environ.get("LANG", "")
    return os.environ.get("TERM") != "linux" and re.search(r"utf-?8", locale, re.I) is not None


COLOR_MODE, UNICODE = detect_colors(), detect_unicode()

PINK, CYAN, PURPLE = (255, 42, 109), (54, 249, 246), (185, 103, 255)
YELLOW, GREEN, ORANGE = (254, 222, 93), (114, 241, 184), (255, 139, 57)
LAV, GRID, TEXT, WHITE = (132, 139, 189), (73, 84, 149), (232, 227, 245), (255, 255, 255)
SKY = [(6, 2, 20), (22, 7, 52), (70, 14, 92), (170, 28, 118)]
SUN = [(255, 238, 112), (255, 166, 64), (255, 64, 122), (205, 32, 196)]
FLOOR = [(70, 12, 96), (18, 5, 40), (8, 3, 20)]
CHROME = [CYAN, (210, 250, 255), WHITE, PINK, ORANGE]
NEON = [CYAN, PURPLE, PINK]
BACKDROP = (26, 21, 40)
HORIZON, GRIDLINE, SHADOW = (255, 120, 215), (255, 46, 190), (14, 3, 30)
MOUNTAIN, MOUNTAIN_RIM = (42, 10, 72), (255, 90, 200)
PROJECT = [CYAN, PINK, PURPLE, GREEN, YELLOW, ORANGE, (46, 226, 250)]
R, B = "\x1b[0m", "\x1b[1m"

FONT = {
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
}

GITHUB = [
    "0009999000", "0999999990", "0900990090", "9900000099", "9900000099",
    "9900000099", "9990000999", "0999009990", "0990009990", "0099009000",
]
BRAND = "Barandev"

COLORS = ",".join([
    "fg:#E8E3F5", "bg:-1", "hl:#FF2A6D:bold", "fg+:#FFFFFF:bold", "bg+:#2B1B4A", "hl+:#36F9F6:bold",
    "gutter:-1", "info:#848BBD", "prompt:#FF2A6D", "pointer:#36F9F6", "marker:#72F1B8",
    "spinner:#FEDE5D", "header:#E8E3F5", "query:#36F9F6:bold", "ghost:#5A5F8F",
    "scrollbar:#FF2A6D", "separator:#495495", "border:#B967FF", "label:#36F9F6:bold",
    "list-border:#B967FF", "input-border:#FF2A6D", "preview-border:#36F9F6",
    "header-border:#FF2A6D", "footer-border:#495495", "footer:#848BBD",
    "list-label:#FF2A6D:bold", "input-label:#FF2A6D:bold", "preview-label:#36F9F6:bold",
])


ANSI16 = [(0, 0, 0), (205, 0, 0), (0, 205, 0), (205, 205, 0), (0, 0, 238), (205, 0, 205), (0, 205, 205), (229, 229, 229),
          (127, 127, 127), (255, 0, 0), (0, 255, 0), (255, 255, 0), (92, 92, 255), (255, 0, 255), (0, 255, 255), (255, 255, 255)]
CUBE = (0, 95, 135, 175, 215, 255)
XTERM256 = [(r, g, b) for r in CUBE for g in CUBE for b in CUBE] + [(8 + 10 * i,) * 3 for i in range(24)]
ASCII = str.maketrans({"▌": "|", "▸": ">", "▶": ">", "◆": "*", "◢": ">", "›": ">", "…": "...", "·": "-", "✖": "x",
                       "━": "=", "┃": "|", "█": "#", "░": ".", "▒": ":", "▓": "#", "↑": "^", "↓": "v"})


def distance(c, p):
    r = (c[0] + p[0]) / 2
    return (2 + r / 256) * (c[0] - p[0]) ** 2 + 4 * (c[1] - p[1]) ** 2 + (3 - r / 256) * (c[2] - p[2]) ** 2


def xterm256(c):
    r, g, b = (0 if v < 48 else 1 if v < 115 else (v - 35) // 40 for v in c)
    cube, gray = 36 * r + 6 * g + b, min(23, max(0, (sum(c) // 3 - 3) // 10))
    return 16 + cube if distance(c, XTERM256[cube]) <= distance(c, XTERM256[216 + gray]) else 232 + gray


def color_index(c):
    if COLOR_MODE == "256":
        return xterm256(c)
    return min(range(16), key=lambda i: distance(c, ANSI16[i]))


@functools.lru_cache(maxsize=65536)
def sgr(layer, c):
    if COLOR_MODE == "truecolor":
        return "\x1b[%d;2;%d;%d;%dm" % ((layer,) + c)
    if COLOR_MODE == "256":
        return "\x1b[%d;5;%dm" % (layer, color_index(c))
    i = color_index(c)
    return "\x1b[%dm" % (layer - 8 + i + (52 if i >= 8 else 0))


def fg(c):
    return sgr(38, c)


def bg(c):
    return sgr(48, c)


def plain(s):
    return s if UNICODE else s.translate(ASCII).encode("ascii", "replace").decode()


def fzf_colors():
    if COLOR_MODE == "truecolor":
        return COLORS
    return re.sub(r"#([0-9A-F]{6})", lambda m: str(color_index(tuple(bytes.fromhex(m.group(1))))), COLORS)


def mix(a, b, t):
    return (int(a[0] + (b[0] - a[0]) * t), int(a[1] + (b[1] - a[1]) * t), int(a[2] + (b[2] - a[2]) * t))


def ramp(stops, t):
    t = min(max(t, 0.0), 1.0) * (len(stops) - 1)
    i = min(int(t), len(stops) - 2)
    return mix(stops[i], stops[i + 1], t - i)


def gradient_text(s, stops):
    n = max(len(s) - 1, 1)
    return "".join(fg(ramp(stops, i / n)) + ch for i, ch in enumerate(s)) + R


def clip(s, n):
    return s if len(s) <= n else s[: n - 1] + "…"


def ease_out(x):
    x = min(max(x, 0.0), 1.0)
    return 1 - (1 - x) ** 3


def project_color(leaf):
    return PROJECT[sum(map(ord, leaf)) % len(PROJECT)]


def format_age(ms):
    s = time.time() - ms / 1000
    if s < 60:
        return "now"
    if s < 3600:
        return "%dm" % (s // 60)
    if s < 86400:
        return "%dh" % (s // 3600)
    return "%dd" % (s // 86400)


def age_color(ms):
    s = time.time() - ms / 1000
    if s < 3600:
        return PINK
    if s < 86400:
        return YELLOW
    if s < 7 * 86400:
        return CYAN
    return LAV


def format_size(n):
    for unit in ("B", "KB", "MB", "GB"):
        if n < 1024 or unit == "GB":
            return ("%.1f %s" % (n, unit)) if unit in ("MB", "GB") else "%d %s" % (n, unit)
        n /= 1024


def pretty_model(m):
    hit = re.match(r"claude-([a-z]+)-(\d+)-(\d+)", m or "")
    return "%s %s.%s" % (hit.group(1).title(), hit.group(2), hit.group(3)) if hit else m


def greeting():
    h = dt.datetime.now().hour
    if 5 <= h < 12:
        return "good morning, %s" % NAME
    if 12 <= h < 17:
        return "good afternoon, %s" % NAME
    if 17 <= h < 22:
        return "good evening, %s" % NAME
    return "late night, %s. let's cook" % NAME


def transcript_tail(path):
    with open(path, "rb") as f:
        f.seek(max(0, os.path.getsize(path) - 262144))
        text = f.read().decode("utf-8", "ignore")
    title = re.findall(r'"customTitle":"((?:[^"\\]|\\.)*)"', text)
    branch = re.findall(r'"gitBranch":"([^"]*)"', text)
    model = re.findall(r'"model":"(claude-[^"]+)"', text)
    return {
        "title": json.loads('"%s"' % title[-1]) if title else None,
        "branch": branch[-1] if branch else None,
        "model": pretty_model(model[-1]) if model else None,
        "size": os.path.getsize(path),
    }


def load_sessions():
    files = {os.path.basename(p)[:-6]: p for p in glob.glob(os.path.join(CLAUDE, "projects", "*", "*.jsonl"))}
    history = os.path.join(CLAUDE, "history.jsonl")
    if not os.path.exists(history):
        return []
    with open(history, encoding="utf-8", errors="replace") as f:
        lines = f.readlines()
    sessions, by_id = [], {}
    for line in reversed(lines):
        hit = re.search(r'"sessionId":"([0-9a-f-]+)"', line)
        if not hit:
            continue
        sid = hit.group(1)
        s = by_id.get(sid)
        if s is None:
            if len(sessions) >= LIMIT or sid not in files:
                continue
            h = json.loads(line)
            s = {"id": sid, "dir": h.get("project", ""), "ts": h.get("timestamp", 0), "path": files[sid], "prompts": [], "count": 0}
            by_id[sid] = s
            sessions.append(s)
        s["count"] += 1
        if len(s["prompts"]) < 5:
            prompt = " ".join(json.loads(line).get("display", "").split())
            if prompt:
                s["prompts"].append(prompt)
    for s in sessions:
        s.update(transcript_tail(s["path"]))
        s["leaf"] = os.path.basename(s["dir"].rstrip("\\/")) or s["dir"]
        if not s["title"]:
            typed = [p for p in s["prompts"] if not re.match(r"/|\[Pasted|\[Image", p)]
            s["title"] = typed[0] if typed else "(untitled)"
    return sessions


class Scene:
    def __init__(self, w, rows):
        self.w, self.rows, self.P = w, rows, rows * 2
        self.hz = int(self.P * 0.62)
        self.G = self.P - self.hz
        self.cx = w / 2
        self.R = min(w * 0.14, self.hz * 0.55)
        self.period = max(3.0, self.R / 4)
        self.scale = 2 if w >= 90 and self.P >= 56 else 1
        self.title_y = max(1, int(self.hz * 0.05))
        rnd = random.Random(7)
        top = max(1, int(self.hz * 0.8))
        self.stars = [(rnd.randrange(w), rnd.randrange(top), rnd.uniform(0, 6.3), rnd.uniform(0.35, 1.0))
                      for _ in range(w * self.hz // 45)]
        self.sky = [ramp(SKY, y / max(self.hz - 1, 1)) for y in range(self.hz)]
        self.floor = [ramp(FLOOR, d / self.G) for d in range(self.G + 1)]
        peaks = [(0.06, 0.30), (0.17, 0.42), (0.29, 0.22), (0.71, 0.26), (0.83, 0.45), (0.95, 0.30)]
        self.ridge = [int(max(0.0, *(hz * self.hz - abs(x / w - px) * self.hz * 2.2 for px, hz in peaks))) for x in range(w)] if w >= 60 else [0] * w

    def pixels(self, t, rise, alphas=None, lift=0.0, cam=0):
        w, hz, G, cx, rad = self.w, self.hz, self.G, self.cx, self.R
        px = [[c] * w for c in self.sky]
        fade = min(1.0, t / 0.8)
        for x, y, phase, b in self.stars:
            px[y][x] = mix(px[y][x], WHITE, b * fade * (0.55 + 0.45 * math.sin(t * 3 + phase)))
        self.draw_meteors(px, t)

        start, end = hz + rad * 1.05, hz - rad * 0.4
        cy = start + (end - start) * rise - lift * rad
        for y in range(max(0, int(cy - rad - 3)), min(hz, int(cy + rad + 4))):
            dy = y + 0.5 - cy
            v = (y + 0.5 - (cy - rad)) / (2 * rad)
            gap = rad >= 8 and v > 0.3 and (y + t * 6) % self.period < (v - 0.3) / 0.7 * self.period * 0.8
            sun, row = ramp(SUN, v), px[y]
            for x in range(max(0, int(cx - rad - 4)), min(w, int(cx + rad + 5))):
                dx = x + 0.5 - cx
                dist = math.sqrt(dx * dx + dy * dy)
                if dist <= rad and not gap:
                    row[x] = sun
                elif rad < dist <= rad + 3:
                    row[x] = mix(row[x], PINK, (1 - (dist - rad) / 3) * 0.3)

        for x, height in enumerate(self.ridge):
            for y in range(max(0, hz - height), hz):
                k = (hz - y) / max(height, 1)
                px[y][x] = mix(MOUNTAIN_RIM, MOUNTAIN, min(1.0, (1 - k) * 4)) if y == hz - height else mix(MOUNTAIN, (8, 2, 22), 1 - k)

        pulse = 0.5 + 0.5 * math.sin(t * 2.2)
        px.append([mix(HORIZON, WHITE, 0.25 * pulse)] * w)
        depth, phase, bottom = G * 5.0, (t * 1.6) % 1.0, G + cam
        lit, last, n = set(), None, 0
        while True:
            d = depth / (n + 1 - phase)
            n += 1
            if d >= bottom:
                continue
            if last is not None and last - d < 2.2:
                break
            lit.add(int(round(d)))
            last = d
        for d in range(1, bottom):
            base = self.floor[min(d, G)]
            if d < G * 0.12:
                base = mix(base, PINK, (0.2 + 0.15 * pulse) * (1 - d / (G * 0.12)))
            line = mix(base, GRIDLINE, 0.15 + 0.85 * min(1.0, d / G))
            if d in lit:
                px.append([line] * w)
                continue
            spacing = d * w / (9.0 * G)
            if spacing < 5:
                px.append([mix(base, line, 0.3)] * w)
                continue
            row = [base] * w
            k = int(cx / spacing) + 1
            for j in range(-k, k + 1):
                x = int(cx + j * spacing)
                if 0 <= x < w:
                    row[x] = line
            px.append(row)

        if alphas:
            self.draw_title(px, t, alphas)
        return px[cam:cam + self.P]

    def draw_meteors(self, px, t):
        for k in range(int(t / 2.6) - 1, int(t / 2.6) + 1):
            rnd = random.Random(k * 7919)
            born = k * 2.6 + rnd.uniform(0, 1.2)
            age = t - born
            if born < 2.2 or not 0 <= age < 0.8:
                continue
            x0, y0 = rnd.uniform(0.15, 0.85) * self.w, rnd.uniform(0.02, 0.35) * self.hz
            vx, vy = rnd.choice((-1, 1)) * self.w * rnd.uniform(0.4, 0.6), self.hz * rnd.uniform(0.3, 0.5)
            for i in range(10):
                x, y = int(x0 + vx * (age - i * 0.012)), int(y0 + vy * (age - i * 0.012))
                if 0 <= x < self.w and 0 <= y < self.hz:
                    px[y][x] = mix(px[y][x], mix(WHITE, CYAN, i / 10), (1 - age / 0.8) * (1 - i / 10))

    def draw_title(self, px, t, alphas):
        s, w, P = self.scale, self.w, self.P
        x0 = int(self.cx - 20 * s)
        sweep = x0 + ((t * 0.9) % 1.6 - 0.3) * 40 * s
        for i, ch in enumerate("CLAUDE"):
            a = alphas[i]
            if a <= 0:
                continue
            gx, gy = x0 + i * 7 * s, self.title_y - int((1 - a) * 6)
            pts = [(gx + fx * s + ax, gy + fy * s + ay, fy * s + ay)
                   for fy, line in enumerate(FONT[ch]) for fx, c in enumerate(line) if c == "#"
                   for ay in range(s) for ax in range(s)]
            for x, y, _ in pts:
                if 0 <= y + 1 < P and 0 <= x + 1 < w:
                    px[y + 1][x + 1] = mix(px[y + 1][x + 1], SHADOW, a * 0.85)
            for x, y, v in pts:
                if 0 <= y < P and 0 <= x < w:
                    c = ramp(CHROME, v / (7 * s - 1))
                    glint = 1 - abs(x - sweep) / (3 * s)
                    if glint > 0:
                        c = mix(c, WHITE, glint * 0.7)
                    px[y][x] = mix(px[y][x], c, a)


def draw_icon(px, x0, y0, alpha):
    for y, line in enumerate(GITHUB):
        for x, a in enumerate(line):
            if not (0 <= y0 + y < len(px) and 0 <= x0 + x < len(px[0])):
                continue
            c = px[y0 + y][x0 + x]
            if (x - 4.5) ** 2 + (y - 4.5) ** 2 <= 20:
                c = mix(c, SHADOW, alpha * 0.9)
            px[y0 + y][x0 + x] = mix(c, ramp(NEON, y / 9), alpha * int(a) / 9)


def icon_cell(top, bottom, tc, bc):
    tc, bc = mix(BACKDROP, tc, top / 9), mix(BACKDROP, bc, bottom / 9)
    if not UNICODE:
        return bg(mix(tc, bc, 0.5)) + " " if top + bottom >= 6 else "\x1b[49m "
    if top and bottom:
        return bg(bc) + fg(tc) + "▀"
    if top:
        return "\x1b[49m" + fg(tc) + "▀"
    if bottom:
        return "\x1b[49m" + fg(bc) + "▄"
    return "\x1b[49m "


def icon_cells():
    lines = []
    for r in range(len(GITHUB) // 2):
        tc, bc = ramp(NEON, 2 * r / 9), ramp(NEON, (2 * r + 1) / 9)
        cells = [icon_cell(int(t), int(b), tc, bc) for t, b in zip(GITHUB[2 * r], GITHUB[2 * r + 1])]
        lines.append("".join(cells) + R)
    return lines


def visible_len(s):
    return len(re.sub(r"\x1b\[[0-9;]*m", "", s))


def to_cells(px, rows, w, overlay):
    lines = []
    for r in range(rows):
        top, bottom = px[2 * r], px[2 * r + 1]
        out, cur_fg, cur_bg = [], None, None
        for x in range(w):
            hit = overlay.get((r, x))
            if hit:
                ch, f = hit
                b = mix(mix(top[x], bottom[x], 0.5), (0, 0, 0), 0.5)
            else:
                ch, f, b = "▀", top[x], bottom[x]
                if not UNICODE:
                    b = mix(f, b, 0.5)
                if f == b or not UNICODE:
                    ch = " "
            if b != cur_bg:
                out.append(bg(b))
                cur_bg = b
            if ch != " " and f != cur_fg:
                out.append(fg(f))
                cur_fg = f
            out.append(ch)
        out.append(R)
        lines.append("".join(out))
    return lines


def put_text(overlay, row, col, text, stops):
    n = max(len(text) - 1, 1)
    for i, ch in enumerate(text):
        overlay[(row, col + i)] = (ch, ramp(stops, i / n))


class ScreenBufferInfo(ctypes.Structure):
    _fields_ = [("size", ctypes.c_short * 2), ("cursor", ctypes.c_short * 2), ("attributes", ctypes.c_ushort),
                ("window", ctypes.c_short * 4), ("max_size", ctypes.c_short * 2)]


class InputRecord(ctypes.Structure):
    _fields_ = [("type", ctypes.c_ushort), ("pad", ctypes.c_ushort), ("data", ctypes.c_ubyte * 16)]


MODIFIER_KEYS = {16, 17, 18, 20, 91, 92, 93}


def open_console():
    con = open("CONOUT$" if WINDOWS else "/dev/tty", "w", encoding="utf-8")
    if WINDOWS:
        kernel, handle, mode = ctypes.windll.kernel32, msvcrt.get_osfhandle(con.fileno()), ctypes.c_uint32()
        if kernel.GetConsoleMode(handle, ctypes.byref(mode)):
            kernel.SetConsoleMode(handle, mode.value | 4)
    return con if UNICODE else PlainConsole(con)


class PlainConsole:
    def __init__(self, con):
        self.con = con

    def write(self, s):
        self.con.write(plain(s))

    def __getattr__(self, name):
        return getattr(self.con, name)


def console_size(con):
    if not WINDOWS:
        return tuple(os.get_terminal_size(con.fileno()))
    info = ScreenBufferInfo()
    if not ctypes.windll.kernel32.GetConsoleScreenBufferInfo(msvcrt.get_osfhandle(con.fileno()), ctypes.byref(info)):
        return 120, 30
    left, top, right, bottom = info.window
    return right - left + 1, bottom - top + 1


class WindowsInput:
    def __init__(self, con):
        kernel = self.kernel = ctypes.windll.kernel32
        kernel.CreateFileW.restype = ctypes.c_void_p
        self.handle = ctypes.c_void_p(kernel.CreateFileW("CONIN$", 0xC0000000, 3, None, 3, 0, None))
        self.mode = ctypes.c_uint32()
        self.ok = bool(kernel.GetConsoleMode(self.handle, ctypes.byref(self.mode)))
        if self.ok:
            kernel.SetConsoleMode(self.handle, 0x1 | 0x10 | 0x80)
            kernel.FlushConsoleInputBuffer(self.handle)

    def pressed(self):
        if not self.ok:
            return msvcrt.kbhit()
        hit, count = False, ctypes.c_uint32()
        while self.kernel.GetNumberOfConsoleInputEvents(self.handle, ctypes.byref(count)) and count.value:
            records, read = (InputRecord * count.value)(), ctypes.c_uint32()
            self.kernel.ReadConsoleInputW(self.handle, records, count.value, ctypes.byref(read))
            for r in records[: read.value]:
                data = bytes(r.data)
                if r.type == 1:
                    down, _, key = struct.unpack_from("<iHH", data)
                    hit |= bool(down) and key not in MODIFIER_KEYS
                elif r.type == 2:
                    _, _, buttons, _, flags = struct.unpack_from("<hhIII", data)
                    hit |= bool(buttons) and flags != 1
        return hit

    def close(self):
        if self.ok:
            self.kernel.FlushConsoleInputBuffer(self.handle)
            self.kernel.SetConsoleMode(self.handle, self.mode)
        while msvcrt.kbhit():
            msvcrt.getwch()
        self.kernel.CloseHandle(self.handle)


class TtyInput:
    def __init__(self, con):
        self.con, self.fd = con, os.open("/dev/tty", os.O_RDONLY)
        self.saved = termios.tcgetattr(self.fd)
        tty.setcbreak(self.fd)
        con.write("\x1b[?1000h\x1b[?1006h")

    def pressed(self):
        hit = False
        while select.select([self.fd], [], [], 0)[0] and os.read(self.fd, 1024):
            hit = True
        return hit

    def close(self):
        self.con.write("\x1b[?1000l\x1b[?1006l")
        self.con.flush()
        termios.tcflush(self.fd, termios.TCIFLUSH)
        termios.tcsetattr(self.fd, termios.TCSADRAIN, self.saved)
        os.close(self.fd)


ConsoleInput = WindowsInput if WINDOWS else TtyInput


def intro_frame(scene, t, u, greet, status):
    w, rows = scene.w, scene.rows
    pan = u * u * (3 - 2 * u)
    bob = (math.sin((t - 1.6) * 1.1 - 0.5) - 0.48) * 0.3 * min(1.0, max(0.0, t - 1.6))
    cam = int(pan * scene.P * 1.2)
    alphas = [min(max((t - 0.45 - i * 0.07) / 0.18, 0.0), 1.0) for i in range(6)]
    px = scene.pixels(t, ease_out(t), alphas, lift=bob + pan * 2.5, cam=cam)
    if w >= 110 and t > 1.2:
        draw_icon(px, w - 23, scene.P - 16 - cam, min(1.0, (t - 1.2) / 0.4))
    overlay, shift = {}, cam // 2
    if u > 0.65:
        dark = (u - 0.65) / 0.35
        return [[mix(c, (0, 0, 0), dark) for c in row] for row in px], overlay

    lines = [(rows - 3, (w - len(status)) // 2, status, [LAV, PURPLE])]
    typed = greet[: int(max(0.0, t - 0.95) * 35)]
    if typed:
        cursor = "▌" if len(typed) < len(greet) or int(t * 4) % 2 else " "
        lines.append((rows - 5, (w - len(greet)) // 2, typed + cursor, [CYAN, WHITE, PINK]))
    if t > 1.8 and u == 0:
        glow = mix(GRID, PINK, 0.5 + 0.5 * math.sin(t * 3))
        prompt = "press any key or click  ▸"
        lines.append((rows - 2, (w - len(prompt)) // 2, prompt, [glow, glow]))
    if w >= 110 and t > 1.4:
        lines.append((rows - 6, w - 11, BRAND, NEON))
    for row, col, text, stops in lines:
        if row - shift >= 0:
            put_text(overlay, row - shift, col, text, stops)
    return px, overlay


def animate(con, loader, state):
    w, h = console_size(con)
    if w < 60 or h < 18:
        return
    scene, greet, keys = Scene(w, h - 1), greeting(), ConsoleInput(con)
    spinner = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏" if UNICODE else "|/-\\"
    con.write("\x1b[?25l\x1b[2J")
    start, closing = time.perf_counter(), None
    try:
        while True:
            t = time.perf_counter() - start
            if keys.pressed() and closing is None and t > 0.15:
                closing = t
            if console_size(con) != (w, h):
                w, h = console_size(con)
                if w < 60 or h < 18:
                    return
                scene = Scene(w, h - 1)
                con.write("\x1b[2J")
            u = 0.0 if closing is None else (t - closing) / 0.9
            if u >= 1:
                return
            if loader.is_alive():
                status = "%s syncing chats" % spinner[int(t * 12) % len(spinner)]
            elif state.get("sessions"):
                status = "◆ %d chats ready" % len(state["sessions"])
            else:
                status = "◆ no chats yet, type a folder next to start one"
            px, overlay = intro_frame(scene, t, u, greet, status)
            con.write("".join("\x1b[%d;1H%s" % (i + 1, line) for i, line in enumerate(to_cells(px, scene.rows, w, overlay))))
            con.flush()
            fps = 30 if t < 90 else 12
            time.sleep(max(0.0, 1 / fps - (time.perf_counter() - start - t)))
    finally:
        keys.close()
        con.write(R + "\x1b[2J\x1b[H\x1b[?25h")
        con.flush()


def outro(con, label, title):
    w, h = console_size(con)
    bar = 36
    title = clip(title, w - 8)
    con.write("\x1b[?25l\x1b[2J")
    con.write("\x1b[%d;%dH%s▶ %s%s" % (h // 2 - 1, (w - len(label) - 2) // 2 + 1, fg(LAV), label, R))
    con.write("\x1b[%d;%dH%s%s" % (h // 2, (w - len(title)) // 2 + 1, B, gradient_text(title, NEON)))
    if w >= 60 and h >= 20:
        for i, line in enumerate(icon_cells()):
            con.write("\x1b[%d;%dH%s" % (h - 7 + i, w - 22, line))
        con.write("\x1b[%d;%dH%s%s" % (h - 5, w - 10, B, gradient_text(BRAND, NEON)))
    for k in range(bar + 1):
        cells = "".join(fg(ramp(NEON, i / (bar - 1))) + "█" for i in range(k)) + fg(GRID) + "░" * (bar - k)
        con.write("\x1b[%d;%dH%s%s" % (h // 2 + 2, (w - bar) // 2 + 1, cells, R))
        con.flush()
        time.sleep(0.011)
    con.write(R + "\x1b[2J\x1b[H\x1b[?25h")
    con.flush()


def preview_text(s, width):
    when = dt.datetime.fromtimestamp(s["ts"] / 1000).strftime("%d %b %H:%M")
    facts = [
        ("folder", s["dir"], TEXT),
        ("branch", s["branch"] or "none", GREEN),
        ("model", s["model"] or "unknown", PURPLE),
        ("active", "%s ago  ·  %s" % (format_age(s["ts"]), when), YELLOW),
        ("prompts", "%d  ·  %s" % (s["count"], format_size(s["size"])), CYAN),
        ("session", s["id"][:8], LAV),
    ]
    out = ["", "  " + B + gradient_text(clip(s["title"], width - 4), NEON),
           "  " + gradient_text("━" * (width - 4), [PINK, PURPLE, CYAN]), ""]
    out += ["  %s◢%s %s%-9s%s%s%s%s" % (fg(PINK), R, fg(LAV), k, R, fg(c), v, R) for k, v, c in facts]
    out += ["", "  " + B + gradient_text("░▒▓ RECENT PROMPTS", [PINK, PURPLE]), ""]
    for p in s["prompts"]:
        color = PURPLE if p.startswith("/") else TEXT
        for j, line in enumerate(textwrap.wrap(p, max(20, width - 6), max_lines=3, placeholder=" …")):
            lead = "  %s›%s " % (fg(CYAN), R) if j == 0 else "    "
            out.append(lead + fg(color) + line + R)
        out.append("")
    return "\n".join(out)


def list_rows(sessions, width):
    leaf_w = min(16, max(len(s["leaf"]) for s in sessions))
    title_w = max(12, width - 14 - leaf_w)
    rows = []
    for i, s in enumerate(sessions):
        pc = project_color(s["leaf"])
        rows.append("%d\t%s▌%s %s%4s%s  %s%s%s  %s%s%s" % (
            i, fg(pc), R, fg(age_color(s["ts"])), format_age(s["ts"]), R,
            fg(TEXT), clip(s["title"], title_w).ljust(title_w), R, fg(pc), clip(s["leaf"], leaf_w), R))
    return rows


def header(sessions, width):
    art = to_cells(Scene(34, 8).pixels(2.0, 1.0), 8, 34, {})
    today = dt.date.today()
    n_today = sum(1 for s in sessions if dt.date.fromtimestamp(s["ts"] / 1000) == today)
    if sessions:
        top = collections.Counter(s["leaf"] for s in sessions).most_common(1)[0][0]
        stats = "%s%d chats  ·  %d today  ·  most active: %s%s%s" % (fg(LAV), len(sessions), n_today, fg(project_color(top)), top, R)
    else:
        stats = fg(LAV) + "no chats yet  ·  type a folder below to start your first one" + R
    text = ["", "", B + gradient_text("C L A U D E", NEON), "", fg(TEXT) + greeting() + R, stats, "", ""]
    room = width - 6 - 34 - 3 - 20
    if room < max(visible_len(t) for t in text):
        return "\n".join(a + "   " + t for a, t in zip(art, text))
    brand = ["", ""] + [line + ("  " + B + gradient_text(BRAND, NEON) if i == 2 else "") for i, line in enumerate(icon_cells())] + [""]
    return "\n".join(a + "   " + t + " " * (room - visible_len(t)) + b for a, t, b in zip(art, text, brand))


def footer(msg, has_chats=True):
    keys = [("↑↓ wheel", "move"), ("enter / double-click", "resume"), ("type", "filter"), ("folder + enter", "new chat"),
            ("ctrl-a", "animations " + ("off" if os.path.exists(STILL) else "on")), ("esc", "shell")]
    if not has_chats:
        keys = [("folder + enter", "start a chat there"), ("esc", "shell")]
    hints = "   ".join("%s%s%s %s%s%s" % (fg(PINK), k, R, fg(LAV), v, R) for k, v in keys)
    return (fg(PINK) + B + "✖ " + msg + R + "\n" + hints) if msg else hints


def fzf_args(head, foot, query, has_chats=True):
    example = r"D:\code\my-project" if WINDOWS else "~/code/my-project"
    if not has_chats:
        args = [
            FZF, "--ansi", "--layout", "reverse", "--style", "full", "--header", head, "--header-first",
            "--footer", foot, "--query", query, "--prompt", "› ", "--info", "hidden",
            "--ghost", "type a folder path, like " + example,
            "--input-label", " NEW CHAT ", "--list-label", " NO CHATS YET ",
            "--color", fzf_colors(), "--bind", "enter:accept-or-print-query",
        ]
    else:
        args = [
            FZF, "--ansi", "--delimiter", "\t", "--with-nth", "2..", "--layout", "reverse", "--tiebreak", "index",
            "--style", "full", "--header", head, "--header-first", "--footer", foot, "--query", query,
            "--prompt", "› ", "--pointer", "▶", "--scrollbar", "┃", "--highlight-line", "--cycle",
            "--info", "inline-right", "--ghost", "search chats, or type a folder for a new one",
            "--input-label", " SEARCH ", "--list-label", " RECENT CHATS ", "--preview-label", " DETAILS ",
            "--preview", ("type" if WINDOWS else "cat") + " {n}.txt", "--preview-window", "right,40%,wrap,<100(down,45%,wrap)",
            "--color", fzf_colors(), "--bind", "enter:accept-or-print-query",
            "--bind", 'ctrl-a:transform-footer("%s" -I "%s" --toggle-animations)' % (sys.executable, os.path.abspath(__file__)),
        ]
    return args if UNICODE else [FZF] + [plain(a) for a in args[1:]] + ["--no-unicode"]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if sys.argv[1:] == ["--toggle-animations"]:
        if os.path.exists(STILL):
            os.remove(STILL)
        else:
            open(STILL, "w").close()
        print(plain(footer("")))
        return
    con = open_console()
    state = {}
    loader = threading.Thread(target=lambda: state.update(sessions=load_sessions()), daemon=True)
    loader.start()
    if not os.path.exists(STILL):
        animate(con, loader, state)
    loader.join()
    sessions = state.get("sessions") or []
    if not FZF:
        con.write(fg(PINK) + "  fzf not found, " + FZF_HELP + "\n" + R)
        return

    w, _ = console_size(con)
    preview_w = int(w * 0.4) - 2 if w >= 100 else w - 4
    os.makedirs(PREVIEWS, exist_ok=True)
    for i, s in enumerate(sessions):
        with open(os.path.join(PREVIEWS, "%d.txt" % i), "w", encoding="utf-8") as f:
            f.write(plain(preview_text(s, preview_w)))
    rows = plain("\n".join(list_rows(sessions, (w - preview_w - 6) if w >= 100 else w - 6))) if sessions else ""
    head = header(sessions, w)
    env = {k: v for k, v in os.environ.items() if k not in ("SHELL", "FZF_DEFAULT_OPTS", "FZF_DEFAULT_OPTS_FILE")}

    msg, query = "", ""
    while True:
        done = subprocess.run(fzf_args(head, footer(msg, bool(sessions)), query, bool(sessions)), input=rows,
                              stdout=subprocess.PIPE, encoding="utf-8", env=env, cwd=PREVIEWS)
        if done.returncode == 2:
            con.write(fg(PINK) + "  fzf failed, " + FZF_HELP + "\n" + R)
            return
        picked = done.stdout.strip("\r\n")
        if not picked:
            return
        hit = re.match(r"(\d+)\t", picked)
        if hit:
            s = sessions[int(hit.group(1))]
            if not os.path.isdir(s["dir"]):
                msg, query = "folder is gone: %s" % s["dir"], ""
                continue
            if not os.path.exists(STILL):
                outro(con, "resuming", s["title"])
            print("resume\t%s\t%s" % (s["dir"], s["id"]))
            return
        path = os.path.abspath(os.path.expanduser(picked.strip().strip('"')))
        if os.path.isdir(path):
            if not os.path.exists(STILL):
                outro(con, "new chat in", path)
            print("new\t%s\t" % path)
            return
        msg, query = 'no chat or folder matches "%s"' % picked.strip(), picked.strip()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
