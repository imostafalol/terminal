# Renders the README images of Parsi Terminal from the app's own layout, colors and fonts.
# The UI metrics, palettes and the Parsi run rule mirror src/ui.rs, src/app.rs,
# src/config.rs and src/bidi.rs. Run: python3 tools/shots.py
import os, math, unicodedata
from PIL import Image, ImageDraw, ImageFont, ImageFilter
from fontTools.ttLib import TTFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A = lambda *p: os.path.join(ROOT, *p)
OUT = A("docs", "img")
S = 1.25  # display scale (125%)
F = A("assets", "fonts")
# Windows look-alike fonts for the renders only (not shipped): Cascadia Mono, Selawik (Segoe UI metrics).
RF = os.environ.get("RENDER_FONTS", os.path.join(os.path.dirname(ROOT), "render-fonts"))
MONO = os.path.join(RF, "CascadiaMono-Regular.ttf")
MONOB = os.path.join(RF, "CascadiaMono-Bold.ttf")
UI = os.path.join(RF, "selawk.ttf")
UIB = os.path.join(RF, "selawksb.ttf")
DJ = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
DJB = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
DJS = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
PARSI = {
    "Vazirmatn": os.path.join(F, "Vazirmatn-Regular.ttf"),
    "Vazir Code": os.path.join(F, "Vazir-Code-Hack.ttf"),
    "Sahel": os.path.join(F, "Sahel.ttf"),
    "Shabnam": os.path.join(F, "Shabnam.ttf"),
    "Samim": os.path.join(F, "Samim.ttf"),
}
_cmaps = {}
def has(path, ch):
    if path not in _cmaps:
        _cmaps[path] = TTFont(path).getBestCmap()
    return ord(ch) in _cmaps[path]
_fc = {}
def font(path, px):
    k = (path, round(px * 4))
    if k not in _fc:
        _fc[k] = ImageFont.truetype(path, max(1, round(px)))
    return _fc[k]

def hx(v):
    if isinstance(v, tuple): return v
    if isinstance(v, str): v = int(v.lstrip("#"), 16)
    return ((v >> 16) & 255, (v >> 8) & 255, v & 255)
def mix(a, b, t):
    a, b = hx(a), hx(b)
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))
def sc(v): return v * S

THEMES = {
 "Parsi Dark": ("#1E1E1E", "#D4D4D4", "#FFFFFF", "#264F78", ["#1E1E1E","#F14C4C","#23D18B","#E5E510","#3B8EEA","#D670D6","#29B8DB","#CCCCCC","#767676","#F14C4C","#23D18B","#F5F543","#3B8EEA","#D670D6","#29B8DB","#F2F2F2"], False),
 "Campbell": ("#0C0C0C", "#CCCCCC", "#FFFFFF", "#3A3A3A", ["#0C0C0C","#C50F1F","#13A10E","#C19C00","#0037DA","#881798","#3A96DD","#CCCCCC","#767676","#E74856","#16C60C","#F9F1A5","#3B78FF","#B4009E","#61D6D6","#F2F2F2"], False),
 "One Half Dark": ("#282C34", "#DCDFE4", "#FFFFFF", "#3E4451", ["#282C34","#E06C75","#98C379","#E5C07B","#61AFEF","#C678DD","#56B6C2","#DCDFE4","#5A6374","#E06C75","#98C379","#E5C07B","#61AFEF","#C678DD","#56B6C2","#DCDFE4"], False),
 "Tokyo Night": ("#1A1B26", "#C0CAF5", "#C0CAF5", "#33467C", ["#15161E","#F7768E","#9ECE6A","#E0AF68","#7AA2F7","#BB9AF7","#7DCFFF","#A9B1D6","#414868","#F7768E","#9ECE6A","#E0AF68","#7AA2F7","#BB9AF7","#7DCFFF","#C0CAF5"], False),
 "Catppuccin Mocha": ("#1E1E2E", "#CDD6F4", "#F5E0DC", "#45475A", ["#45475A","#F38BA8","#A6E3A1","#F9E2AF","#89B4FA","#F5C2E7","#94E2D5","#BAC2DE","#585B70","#F38BA8","#A6E3A1","#F9E2AF","#89B4FA","#F5C2E7","#94E2D5","#A6ADC8"], False),
 "Dracula": ("#282A36", "#F8F8F2", "#F8F8F2", "#44475A", ["#21222C","#FF5555","#50FA7B","#F1FA8C","#BD93F9","#FF79C6","#8BE9FD","#F8F8F2","#6272A4","#FF6E6E","#69FF94","#FFFFA5","#D6ACFF","#FF92DF","#A4FFFF","#FFFFFF"], False),
 "Solarized Dark": ("#002B36", "#839496", "#93A1A1", "#073642", ["#073642","#DC322F","#859900","#B58900","#268BD2","#D33682","#2AA198","#EEE8D5","#586E75","#CB4B16","#586E75","#657B83","#839496","#6C71C4","#93A1A1","#FDF6E3"], False),
 "Nord": ("#2E3440", "#D8DEE9", "#D8DEE9", "#434C5E", ["#3B4252","#BF616A","#A3BE8C","#EBCB8B","#81A1C1","#B48EAD","#88C0D0","#E5E9F0","#4C566A","#BF616A","#A3BE8C","#EBCB8B","#81A1C1","#B48EAD","#8FBCBB","#ECEFF4"], False),
 "One Half Light": ("#FAFAFA", "#383A42", "#4F525D", "#C8DDF5", ["#383A42","#E45649","#50A14F","#C18401","#0184BC","#A626A4","#0997B3","#FAFAFA","#4F525D","#DF6C75","#98C379","#E4C07A","#61AFEF","#C577DD","#56B5C1","#FFFFFF"], True),
}

class Pal:
    def __init__(self, name):
        bg, fg, cur, sel, ansi, light = THEMES[name]
        self.name = name
        self.bg, self.fg, self.cursor, self.sel = hx(bg), hx(fg), hx(cur), hx(sel)
        self.ansi = [hx(c) for c in ansi]
        self.light = light
        self.chrome = mix(self.bg, (0, 0, 0), 0.06) if light else mix(self.bg, (255, 255, 255), 0.045)
        self.text = hx(0x1A1A1A) if light else (255, 255, 255)
        self.accent = hx(0x005FB8) if light else hx(0x60CDFF)
        self.card = mix(self.bg, (255, 255, 255), 0.7) if light else mix(self.bg, (255, 255, 255), 0.06)
        self.menu = hx(0xF9F9F9) if light else hx(0x2C2C2C)

# ---------------- bidi (same rule as src/bidi.rs) ----------------
def is_rtl(c):
    u = ord(c)
    if 0x0660 <= u <= 0x0669 or 0x06F0 <= u <= 0x06F9: return False
    return (0x0590 <= u <= 0x08FF) or (0xFB1D <= u <= 0xFDFF) or (0xFE70 <= u <= 0xFEFF)
def klass(c):
    if is_rtl(c) or c in "\u200c\u200d\u200f": return "R"
    if c.isalpha() and ord(c) >= 0x41: return "L"
    return "N"
def rtl_runs(chars):
    """Mirror of src/bidi.rs rtl_runs."""
    n = len(chars); cl = [klass(c) for c in chars]; runs = []; i = 0
    sp = lambda k: chars[k] == " "
    while i < n:
        while i < n and sp(i): i += 1
        if i >= n: break
        s0 = i; j = i; last = i
        while j < n:
            if sp(j):
                k = j
                while k < n and sp(k): k += 1
                if k - j >= 2 or k >= n: break
                j = k
            else:
                last = j; j += 1
        fs = next((k for k in range(s0, last + 1) if cl[k] != "N"), None)
        if fs is not None:
            if cl[fs] == "R": runs.append((fs, last))
            else: runs.extend(ltr_runs(chars, cl, s0, last))
        i = j
    return runs

def ltr_runs(chars, cl, s0, e):
    n = e + 1; runs = []; i = s0
    while i < n:
        if cl[i] != "R": i += 1; continue
        st = en = i; j = i + 1
        while j < n:
            if cl[j] == "R": en = j; j += 1
            elif cl[j] == "L": break
            else:
                k = j; found = False
                while k < n:
                    if cl[k] == "R": found = True; break
                    if cl[k] == "L": break
                    k += 1
                if found: en = k; j = k + 1
                else: break
        k = en + 1
        while k < n and chars[k] in TRAIL: k += 1
        if not (k < n and (klass(chars[k]) == "L" or chars[k].isdigit())): en = k - 1
        runs.append((st, en)); i = en + 1
    return runs
TRAIL = set(".:!?،؛؟»«)(\"'…")

# ---------------- canvas helpers ----------------
class G:
    def __init__(self, w, h, bg=(0, 0, 0, 0)):
        self.im = Image.new("RGBA", (round(w), round(h)), bg)
        self.d = ImageDraw.Draw(self.im)
    def rect(self, r, c, a=1.0):
        self._blend(lambda d: d.rectangle([r[0], r[1], r[2] - 1, r[3] - 1], fill=hx(c) + (int(255 * a),)))
    def rrect(self, r, rad, c, a=1.0, outline=None, ow=1, oa=1.0):
        def f(d):
            if c is not None:
                d.rounded_rectangle([r[0], r[1], r[2] - 1, r[3] - 1], radius=rad, fill=hx(c) + (int(255 * a),))
            if outline is not None:
                d.rounded_rectangle([r[0], r[1], r[2] - 1, r[3] - 1], radius=rad, outline=hx(outline) + (int(255 * oa),), width=max(1, round(ow)))
        self._blend(f)
    def line(self, x0, y0, x1, y1, c, a=1.0, w=1):
        self._blend(lambda d: d.line([x0, y0, x1, y1], fill=hx(c) + (int(255 * a),), width=max(1, round(w))))
    def ellipse(self, r, c, a=1.0, outline=None, ow=1):
        self._blend(lambda d: d.ellipse(r, fill=(hx(c) + (int(255 * a),)) if c else None, outline=(hx(outline) + (255,)) if outline else None, width=max(1, round(ow))))
    def _blend(self, fn):
        ov = Image.new("RGBA", self.im.size, (0, 0, 0, 0))
        fn(ImageDraw.Draw(ov))
        self.im.alpha_composite(ov)
    def text(self, s, x, y, px, c, a=1.0, path=UI, anchor="la", rtl=False):
        f = font(path, px)
        kw = {"direction": "rtl"} if rtl else {}
        self._blend(lambda d: d.text((x, y), s, font=f, fill=hx(c) + (int(255 * a),), anchor=anchor, **kw))
    def tlen(self, s, px, path=UI, rtl=False):
        kw = {"direction": "rtl"} if rtl else {}
        return font(path, px).getlength(s, **kw)
    def text_mid(self, s, r, px, c, a=1.0, path=UI, align="l", rtl=None):
        if rtl is None: rtl = any(is_rtl(ch) for ch in s)
        cy = (r[1] + r[3]) / 2
        if align == "l": x, an = r[0], "lm"
        elif align == "r": x, an = r[2], "rm"
        else: x, an = (r[0] + r[2]) / 2, "mm"
        self.text(s, x, cy, px, c, a, path, an, rtl)

def shadow(base, r, rad, strength=0.5, blur=None):
    blur = blur or sc(18)
    m = Image.new("L", base.size, 0)
    ImageDraw.Draw(m).rounded_rectangle([r[0], r[1] + sc(6), r[2], r[3] + sc(10)], radius=rad, fill=int(255 * strength))
    m = m.filter(ImageFilter.GaussianBlur(blur))
    base.alpha_composite(Image.composite(Image.new("RGBA", base.size, (0, 0, 0, 255)), Image.new("RGBA", base.size, (0, 0, 0, 0)), m))

# ---------------- icons ----------------
def profile_icon(g, kind, r):
    x0, y0, x1, y1 = r; w = x1 - x0; rad = sc(3)
    if kind == "cmd":
        g.rrect(r, rad, 0x0C0C0C, outline=0xA0A0A0); g.text_mid("C:\\", r, sc(7), 0xFFFFFF, path=MONO, align="c")
    elif kind == "powershell":
        g.rrect(r, rad, 0x2671BE); g.text_mid(">_", r, sc(8.5), 0xFFFFFF, path=MONO, align="c")
    elif kind == "pwsh":
        g.rrect(r, rad, 0x0D2A4A, outline=0x4AA3F0); g.text_mid(">_", r, sc(8.5), 0x9AD0FF, path=MONO, align="c")
    elif kind == "git":
        g.rrect(r, rad, 0xF05033); g.text_mid("$_", r, sc(8.5), 0xFFFFFF, path=MONO, align="c")
    elif kind == "wsl":
        g.ellipse(r, 0xE95420); g.text_mid("λ", r, sc(10), 0xFFFFFF, path=DJS, align="c")
    else:
        g.rrect(r, rad, 0x4A4A4A); g.text_mid(">_", r, sc(8.5), 0xFFFFFF, path=MONO, align="c")

def ic_close(g, cx, cy, sz, c, a=1.0):
    h = sz / 2; g.line(cx - h, cy - h, cx + h, cy + h, c, a, sc(1)); g.line(cx - h, cy + h, cx + h, cy - h, c, a, sc(1))
def ic_plus(g, cx, cy, sz, c, a=1.0):
    h = sz / 2; g.line(cx - h, cy, cx + h, cy, c, a, sc(1.1)); g.line(cx, cy - h, cx, cy + h, c, a, sc(1.1))
def ic_down(g, cx, cy, sz, c, a=1.0):
    h = sz / 2; g.line(cx - h, cy - h / 2, cx, cy + h / 2, c, a, sc(1.1)); g.line(cx, cy + h / 2, cx + h, cy - h / 2, c, a, sc(1.1))

# ---------------- terminal content ----------------
# A line is a list of (text, style). style: dict(fg=ansi index or rgb, bg=, bold=)
def T(*parts):
    out = []
    for p in parts:
        if isinstance(p, str): out.append((p, {}))
        else: out.append(p)
    return out
def C(s, fg=None, bg=None, bold=False, dim=False): return (s, {"fg": fg, "bg": bg, "bold": bold, "dim": dim})

class Term:
    def __init__(self, pal, fsize=12, parsi="Vazirmatn", parsi_scale=1.0):
        self.pal = pal; self.px = sc(fsize) * 96 / 72
        self.f = font(MONO, self.px)
        self.cw = self.f.getlength("M")
        asc, desc = self.f.getmetrics(); self.ch = round((asc + desc) * 1.0)
        self.asc = asc
        self.parsi = PARSI[parsi]; self.pscale = parsi_scale
    def color(self, v, default):
        if v is None: return default
        if isinstance(v, int): return self.pal.ansi[v]
        return hx(v)
    def draw(self, g, rect, lines, cursor=None, pad=8, focus=True):
        x0, y0 = rect[0] + sc(pad), rect[1] + sc(pad)
        for row, line in enumerate(lines):
            cells = []
            for txt, st in line:
                for ch in txt:
                    u = ord(ch)
                    if cells and (u in (0x200C, 0x200D) or 0x064B <= u <= 0x065F or u == 0x0670):
                        cells[-1] = (cells[-1][0] + ch, cells[-1][1])  # zero-width: rides on the cell before (as in ui.rs)
                        continue
                    cells.append((ch, st))
            y = y0 + row * self.ch
            if y > rect[3]: break
            # backgrounds
            for i, (ch, st) in enumerate(cells):
                if st.get("bg") is not None:
                    g.rect((x0 + i * self.cw, y, x0 + (i + 1) * self.cw + 0.6, y + self.ch), self.color(st["bg"], self.pal.bg))
            chars = [c[0] for c, _ in cells]
            full = [c for c, _ in cells]
            runs = rtl_runs(chars)
            inrun = set()
            for a, b in runs: inrun.update(range(a, b + 1))
            for i, (ch, st) in enumerate(cells):
                if i in inrun or ch == " ": continue
                ch = ch[0]
                fg = self.color(st.get("fg"), self.pal.fg)
                if st.get("bold") and isinstance(st.get("fg"), int) and st["fg"] < 8: fg = self.pal.ansi[st["fg"] + 8]
                alpha = 0.6 if st.get("dim") else 1.0
                path = MONOB if st.get("bold") else MONO
                if not has(MONO, ch):
                    path = DJB if st.get("bold") else DJ
                    if not has(DJ, ch): path = DJS
                cx = x0 + i * self.cw
                ow = unicodedata.east_asian_width(ch) in "WF"
                f = font(path, self.px)
                w = f.getlength(ch)
                xx = cx + ((self.cw * (2 if ow else 1)) - w) / 2 if path not in (MONO, MONOB) else cx
                if ch in "─│╭╮╰╯├┤┬┴┼═║╔╗╚╝━┃▀▄█▌▐░▒▓⎿⏵✻✔":
                    self.box(g, ch, cx, y, fg, alpha)
                    continue
                g.text(ch, xx, y + self.asc, self.px, fg, alpha, path, "ls")
            for a, b in runs:
                seg = "".join(full[a:b + 1]).rstrip()
                st = cells[a][1]
                fg = self.color(st.get("fg"), self.pal.fg)
                span = (b - a + 1) * self.cw
                fpx = self.px * self.pscale * 0.98
                f = font(self.parsi, fpx)
                w = f.getlength(seg, direction="rtl")
                if w > span:
                    fpx *= span / w; f = font(self.parsi, fpx); w = f.getlength(seg, direction="rtl")
                xl = x0 + a * self.cw
                # same as render.rs: one RTL layout, drawn from the run's first cell on the grid baseline
                g.text(seg, xl, y + self.asc, fpx, fg, 1.0, self.parsi, "ls", True)
                if st.get("bold"):
                    g.text(seg, xl + sc(0.4), y + self.asc, fpx, fg, 1.0, self.parsi, "ls", True)
        if cursor:
            r, c = cursor
            cx, cy = x0 + c * self.cw, y0 + r * self.ch
            if focus: g.rect((cx, cy, cx + self.cw, cy + self.ch), self.pal.cursor, 0.9)
            else: g.rrect((cx, cy, cx + self.cw, cy + self.ch), 0, None, outline=self.pal.cursor)
    def box(self, g, ch, x, y, c, a):
        w, h = self.cw, self.ch; mx, my = x + w / 2, y + h / 2; t = max(1, sc(1))
        L = lambda *p: g.line(*p, c, a, t)
        if ch in "─━═": L(x, my, x + w, my)
        elif ch in "│┃║": L(mx, y, mx, y + h)
        elif ch == "╭": g._blend(lambda d: d.arc([mx, my, mx + w, my + h], 180, 270, fill=hx(c) + (int(255 * a),), width=round(t))); L(mx, my + h / 2, mx, y + h); L(mx + w / 2, my, x + w, my)
        elif ch == "╮": g._blend(lambda d: d.arc([mx - w, my, mx, my + h], 270, 360, fill=hx(c) + (int(255 * a),), width=round(t))); L(mx, my + h / 2, mx, y + h); L(x, my, mx - w / 2, my)
        elif ch == "╰": g._blend(lambda d: d.arc([mx, my - h, mx + w, my], 90, 180, fill=hx(c) + (int(255 * a),), width=round(t))); L(mx, y, mx, my - h / 2); L(mx + w / 2, my, x + w, my)
        elif ch == "╯": g._blend(lambda d: d.arc([mx - w, my - h, mx, my], 0, 90, fill=hx(c) + (int(255 * a),), width=round(t))); L(mx, y, mx, my - h / 2); L(x, my, mx - w / 2, my)
        elif ch == "├": L(mx, y, mx, y + h); L(mx, my, x + w, my)
        elif ch == "┤": L(mx, y, mx, y + h); L(x, my, mx, my)
        elif ch == "⎿": L(x + w * 0.3, y, x + w * 0.3, my + h * 0.1); L(x + w * 0.3, my + h * 0.1, x + w, my + h * 0.1)
        elif ch == "⏵": g._blend(lambda d: d.polygon([(x + w * 0.2, my - h * 0.22), (x + w * 0.85, my), (x + w * 0.2, my + h * 0.22)], fill=hx(c) + (int(255 * a),)))
        elif ch == "✻":
            for k in range(6):
                an = math.pi * k / 3
                L(mx - math.cos(an) * w * 0.38, my - math.sin(an) * w * 0.38, mx + math.cos(an) * w * 0.38, my + math.sin(an) * w * 0.38)
        elif ch == "✔": g.line(x + w * 0.15, my, x + w * 0.4, my + h * 0.2, c, a, t * 1.6); g.line(x + w * 0.4, my + h * 0.2, x + w * 0.9, my - h * 0.25, c, a, t * 1.6)
        elif ch == "█": g.rect((x, y, x + w + 0.5, y + h), c, a)
        elif ch == "▌": g.rect((x, y, mx, y + h), c, a)
        elif ch == "▀": g.rect((x, y, x + w + 0.5, my), c, a)
        elif ch == "▄": g.rect((x, my, x + w + 0.5, y + h), c, a)
        else: L(x, my, x + w, my)

# ---------------- window ----------------
def window(pal, W, H, tabs, active, body, menu=None, title_focus=True):
    """tabs: list of (title, icon). body(g, rect) draws the content area."""
    W, H = sc(W), sc(H)
    g = G(W, H, pal.chrome + (255,))
    bar_h = sc(40)
    tab_top = sc(8); tab_h = bar_h - tab_top
    cap_w = sc(46)
    caps_left = W - cap_w * 3
    # caption buttons
    cx = caps_left
    for k in ("min", "max", "close"):
        mx, my = cx + cap_w / 2, sc(16)
        if k == "min": g.line(mx - sc(5), my, mx + sc(5), my, pal.text, 1, sc(1))
        elif k == "max": g.rrect((mx - sc(5), my - sc(5), mx + sc(5), my + sc(5)), sc(1.5), None, outline=pal.text, ow=sc(1))
        else: ic_close(g, mx, my, sc(10), pal.text)
        cx += cap_w
    left = sc(8)
    btn_w = sc(40)
    avail = max(caps_left - left - btn_w * 2 - sc(48), sc(100))
    n = max(1, len(tabs))
    tab_w = math.floor(min(max(avail / n, sc(60)), sc(240)))
    x = left; rad = sc(8)
    for i, (title, icon) in enumerate(tabs):
        r = (x, tab_top, x + tab_w, bar_h)
        act = i == active
        if act:
            g.rrect((r[0], r[1], r[2], r[3] + rad), rad, pal.bg)
            g.rect((r[0] - rad, r[3] - rad, r[0], r[3]), pal.bg)
            g.rrect((r[0] - rad * 2, r[3] - rad * 2, r[0], r[3]), rad, pal.chrome)
            g.rect((r[2], r[3] - rad, r[2] + rad, r[3]), pal.bg)
            g.rrect((r[2], r[3] - rad * 2, r[2] + rad * 2, r[3]), rad, pal.chrome)
        elif i + 1 != active and i + 1 < len(tabs):
            g.line(r[2], r[1] + sc(9), r[2], r[3] - sc(9), pal.text, 0.15)
        isz = sc(16); iy = r[1] + (tab_h - isz) / 2 - sc(1)
        profile_icon(g, icon, (r[0] + sc(12), iy, r[0] + sc(12) + isz, iy + isz))
        csz = sc(26)
        g.text_mid(title, (r[0] + sc(36), r[1], r[2] - csz - sc(8), r[3] - sc(2)), sc(12), pal.text, 1.0 if act else 0.78)
        ic_close(g, r[2] - csz / 2 - sc(6), r[1] + tab_h / 2 - sc(1), sc(8), pal.text, 0.9 if act else 0.55)
        x += tab_w
    # + and dropdown
    br = (x + sc(4), tab_top + sc(2), x + sc(40), tab_top + tab_h - sc(6))
    ic_plus(g, (br[0] + br[2]) / 2, (br[1] + br[3]) / 2, sc(11), pal.text)
    dr = (br[2], br[1], br[2] + sc(30), br[3])
    ic_down(g, (dr[0] + dr[2]) / 2, (dr[1] + dr[3]) / 2, sc(8), pal.text)
    content = (0, bar_h, W, H)
    g.rect(content, pal.bg)
    body(g, content)
    if menu: menu(g, dr)
    # window frame
    mask = Image.new("L", g.im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius=sc(8), fill=255)
    g.im.putalpha(mask)
    ImageDraw.Draw(g.im).rounded_rectangle([0, 0, W - 1, H - 1], radius=sc(8), outline=(128, 128, 128, 90), width=1)
    return g.im

def framed(win, bg=None, margin=36, out=None):
    """Put a window on a soft backdrop with a shadow."""
    m = sc(margin)
    W, H = win.size[0] + m * 2, win.size[1] + m * 2
    if bg is None: bg = ((32, 46, 110), (10, 14, 34))
    base = gradient(int(W), int(H), *bg)
    shadow(base, (m, m, m + win.size[0], m + win.size[1]), sc(8), 0.55, sc(22))
    base.alpha_composite(win, (int(m), int(m)))
    if out: base.convert("RGB").save(os.path.join(OUT, out), quality=92)
    return base

def gradient(W, H, c0, c1, glow=(96, 205, 255)):
    import numpy as np
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    x /= W; y /= H
    t = np.clip(x * 0.45 + y * 0.75, 0, 1)[..., None] / 1.2
    a = np.array(c0, np.float32) * (1 - t) + np.array(c1, np.float32) * t
    d = np.sqrt(((x - 0.85) * W / H) ** 2 + (y - 0.95) ** 2)[..., None]
    gl = np.clip(1 - d / 0.9, 0, 1) ** 2 * 0.35
    a = a * (1 - gl) + np.array(glow, np.float32) * gl
    d2 = np.sqrt(((x - 0.1) * W / H) ** 2 + (y - 0.05) ** 2)[..., None]
    g2 = np.clip(1 - d2 / 0.8, 0, 1) ** 2 * 0.25
    a = a * (1 - g2) + np.array((198, 139, 255), np.float32) * g2
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8), "RGB").convert("RGBA")

def save(im, name):
    im.convert("RGB").save(os.path.join(OUT, name), optimize=True)

# ---------------- scene content ----------------
USER = "C:\\Users\\Mostafa"
def ps_prompt(cmd="", path=USER):
    return T(C("PS " + path + "> ", 7), C(cmd, 3) if cmd.split(" ")[0:1] else "", ) if False else T("PS " + path + "> ", C(cmd.split(" ")[0], 3), C(cmd[len(cmd.split(" ")[0]):], 7))

def claude_lines():
    o = 208
    OR = "#D97757"
    G_ = "#9CA3AF"
    L = []
    L.append(T(C("╭───────────────────────────────────────────────────╮", OR)))
    L.append(T(C("│ ", OR), C("✻", OR), C(" Welcome to ", None), C("Claude Code", None, bold=True), C("!", None), C("                     │", OR)))
    L.append(T(C("│                                                   │", OR)))
    L.append(T(C("│   ", OR), C("/help for help, /status for your current setup", G_), C("  │", OR)))
    L.append(T(C("│                                                   │", OR)))
    L.append(T(C("│   ", OR), C("cwd: C:\\Users\\Mostafa\\projects\\daftar", G_), C("              │", OR)))
    L.append(T(C("╰───────────────────────────────────────────────────╯", OR)))
    L.append(T(""))
    L.append(T(C("> ", G_), C("یک تابع بنویس که ارقام پارسی را به انگلیسی تبدیل کند", G_)))
    L.append(T(""))
    L.append(T(C("● ", "#FFFFFF"), "حتماً! این تابع هر رقم ۰ تا ۹ پارسی را با رقم لاتین جایگزین می‌کند:"))
    L.append(T(""))
    L.append(T(C("● ", "#23D18B"), C("Write", None, bold=True), C("(src/digits.rs)", G_)))
    L.append(T(C("  ⎿  ", G_), C("Wrote ", G_), C("9", None, bold=True), C(" lines to ", G_), C("src/digits.rs", None, bold=True)))
    L.append(T(C("     1 ", G_), C("pub fn ", "#569CD6"), C("to_latin", "#DCDCAA"), "(s: &", C("str", "#4EC9B0"), ") -> ", C("String", "#4EC9B0"), " {"))
    L.append(T(C("     2 ", G_), "    s.chars().map(|c| ", C("match", "#C586C0"), " c {"))
    L.append(T(C("     3 ", G_), C("        '۰'", "#CE9178"), C("..=", None), C("'۹'", "#CE9178"), " => char::from_u32(c ", C("as", "#569CD6"), " u32 - ", C("0x06F0", "#B5CEA8"), " + ", C("48", "#B5CEA8"), ")"))
    L.append(T(C("     4 ", G_), "            .unwrap(),"))
    L.append(T(C("     5 ", G_), "        _ => c,"))
    L.append(T(C("     6 ", G_), "    }).collect()"))
    L.append(T(C("     7 ", G_), "}"))
    L.append(T(""))
    L.append(T(C("● ", "#FFFFFF"), "تمام شد. حالا «۱۴۰۵» به «1405» تبدیل می‌شود و بقیهٔ متن دست نمی‌خورد."))
    L.append(T(""))
    L.append(T(C("╭───────────────────────────────────────────────────────────────────────────────────╮", G_)))
    L.append(T(C("│ ", G_), C("> ", None), "برای عددهای عربی هم یک تست اضافه کن", C("                                              │", G_)))
    L.append(T(C("╰───────────────────────────────────────────────────────────────────────────────────╯", G_)))
    L.append(T(C("  ? for shortcuts", G_), C("                                                    ⏵⏵ accept edits on", "#C586C0")))
    return L

def fix_box(lines, width):
    """Pads box rows so the right border lands on `width` columns."""
    out = []
    for ln in lines:
        txt = "".join(t for t, _ in ln)
        if txt.endswith("│") and len(txt) != width:
            last_t, last_s = ln[-1]
            core = last_t.rstrip("│").rstrip(" ")
            need = width - (len(txt) - len(last_t)) - len(core) - 1
            ln = ln[:-1] + [(core + " " * max(0, need) + "│", last_s)]
        out.append(ln)
    return out

def scene_claude(pal_name="Parsi Dark", parsi="Vazirmatn", out="claude-code.png", W=1180, H=720, frame=False):
    pal = Pal(pal_name)
    term = Term(pal, 11.5, parsi)
    tabs = [("Claude Code", "custom"), ("Windows PowerShell", "powershell"), ("Ubuntu", "wsl")]
    L = claude_lines()
    L = fix_box(L[:7], 53) + L[7:24] + fix_box(L[24:27], 85) + L[27:]
    def body(g, r):
        term.draw(g, r, L, cursor=(25, 39))
    im = window(pal, W, H, tabs, 0, body)
    return im

def scene_split(out="split-panes.png"):
    pal = Pal("Parsi Dark")
    term = Term(pal, 11)
    tabs = [("Windows PowerShell", "powershell"), ("Command Prompt", "cmd"), ("Ubuntu", "wsl")]
    left = [
        T("Windows PowerShell"),
        T("Copyright (C) Microsoft Corporation. All rights reserved."),
        T(""),
        ps_prompt("cd Documents"),
        T("PS C:\\Users\\Mostafa\\Documents> ", C("Get-ChildItem", 3)),
        T(""),
        T("    Directory: C:\\Users\\Mostafa\\Documents"),
        T(""),
        T(C("Mode                 LastWriteTime         Length Name", 2)),
        T(C("----                 -------------         ------ ----", 2)),
        T("d----          12/9/2026  10:14 AM                ", C("پروژه ترمینال", 6)),
        T("d----          12/7/2026   6:02 PM                ", C("عکس‌های سفر", 6)),
        T("-a---         12/10/2026   9:41 PM          18204 گزارش پاییز.docx"),
        T("-a---         12/11/2026   8:15 AM           2381 یادداشت‌ها.txt"),
        T("-a---          12/1/2026   1:30 PM         402117 budget-1405.xlsx"),
        T(""),
        T("PS C:\\Users\\Mostafa\\Documents> ", C("Get-Content", 3), " ", C(".\\یادداشت‌ها.txt", 6)),
        T("خرید: نان، پنیر، سبزی خوردن"),
        T("جلسه با تیم ساعت ۱۰ صبح"),
        T("تمدید دامنه تا ۲۰ آذر"),
        T("PS C:\\Users\\Mostafa\\Documents> "),
    ]
    tr = [
        T("Microsoft Windows [Version 10.0.26100.2605]"),
        T("(c) Microsoft Corporation. All rights reserved."),
        T(""),
        T("C:\\Users\\Mostafa>echo سلام دنیا"),
        T("سلام دنیا"),
        T(""),
        T("C:\\Users\\Mostafa>date /t"),
        T("Fri 12/11/2026"),
        T(""),
        T("C:\\Users\\Mostafa>"),
    ]
    br = [
        T(C("mostafa@DESKTOP", 2, bold=True), ":", C("~", 4, bold=True), "$ cat hafez.txt"),
        T("اگر آن ترک شیرازی به دست آرد دل ما را"),
        T("به خال هندویش بخشم سمرقند و بخارا را"),
        T(C("mostafa@DESKTOP", 2, bold=True), ":", C("~", 4, bold=True), "$ ls"),
        T(C("کتاب‌ها", 4, bold=True), "  ", C("projects", 4, bold=True), "  hafez.txt  نامه.md"),
        T(C("mostafa@DESKTOP", 2, bold=True), ":", C("~", 4, bold=True), "$ "),
    ]
    def body(g, r):
        x0, y0, x1, y1 = r
        mid = x0 + (x1 - x0) * 0.56
        ymid = y0 + (y1 - y0) * 0.5
        term.draw(g, (x0, y0, mid, y1), left, cursor=(20, 29), focus=False)
        term.draw(g, (mid + 1, y0, x1, ymid), tr, cursor=(9, 15), focus=False)
        term.draw(g, (mid + 1, ymid + 1, x1, y1), br, cursor=(5, 15), focus=True)
        g.rect((mid, y0, mid + 1, y1), pal.text, 0.18)
        g.rect((mid + 1, ymid, x1, ymid + 1), pal.text, 0.18)
        g.rrect((mid + 1, ymid + 1, x1, y1), 0, None, outline=pal.accent)
    return window(pal, 1240, 720, tabs, 0, body)

def scene_compare():
    pal = Pal("Campbell")
    term = Term(pal, 12.5)
    lines_txt = [
        "> سلام! امروز چه کاری انجام بدهم؟",
        "",
        "فایل «گزارش.md» ساخته شد و ۳ بخش دارد.",
        "",
        "اگر آن ترک شیرازی به دست آرد دل ما را",
    ]
    W, H = 640, 260
    def broken(g, r):
        x0, y0 = r[0] + sc(10), r[1] + sc(10)
        for row, s in enumerate(lines_txt):
            for i, ch in enumerate(s):
                if ch == " ": continue
                path = MONO if has(MONO, ch) else DJS
                g.text(ch, x0 + i * term.cw, y0 + row * term.ch + term.asc, term.px, pal.fg, 1, path, "ls")
    def good(g, r):
        term.draw(g, r, [T(s) for s in lines_txt], pad=10)
    out = []
    for fn in (broken, good):
        gg = G(sc(W), sc(H), pal.bg + (255,))
        fn(gg, (0, 0, sc(W), sc(H)))
        out.append(gg.im)
    return out

def scene_menu():
    pal = Pal("Parsi Dark")
    term = Term(pal, 11.5)
    tabs = [("Windows PowerShell", "powershell"), ("Claude Code", "custom")]
    L = [T("Windows PowerShell"), T("Copyright (C) Microsoft Corporation. All rights reserved."), T(""),
         T("Install the latest PowerShell for new features and improvements! https://aka.ms/PSWindows"), T(""),
         ps_prompt("claude"), ]
    profs = [("Windows PowerShell", "powershell"), ("Command Prompt", "cmd"), ("PowerShell 7", "pwsh"), ("Git Bash", "git"), ("Ubuntu", "wsl"), ("Claude Code", "custom"), ("Codex", "custom")]
    def body(g, r): term.draw(g, r, L, cursor=(5, 24))
    def menu(g, dr):
        x = dr[0] - sc(60); y = dr[3] + sc(6); w = sc(330)
        item_h = sc(36); sep = sc(9)
        h = sc(12) + item_h * (len(profs) + 5) + sep * 2
        card = (x, y, x + w, y + h)
        shadow(g.im, card, sc(8), 0.5, sc(14))
        g.rrect(card, sc(8), pal.menu, outline=pal.text, oa=0.1)
        yy = y + sc(6)
        def row(yy, label, hint, icon=None, glyph=None, hover=False):
            r = (x + sc(5), yy, x + w - sc(5), yy + item_h)
            if hover: g.rrect(r, sc(5), pal.text, 0.07)
            ir = (r[0] + sc(10), r[1] + (item_h - sc(16)) / 2, r[0] + sc(26), r[1] + (item_h - sc(16)) / 2 + sc(16))
            if icon: profile_icon(g, icon, ir)
            if glyph: glyph(g, ir)
            g.text_mid(label, (r[0] + sc(38), r[1], r[2] - sc(110), r[3]), sc(12.5), pal.text)
            if hint: g.text_mid(hint, (r[2] - sc(140), r[1], r[2] - sc(10), r[3]), sc(11), pal.text, 0.5, align="r")
        for i, (n, ic) in enumerate(profs):
            row(yy, n, "Ctrl+Shift+%d" % (i + 1), icon=ic, hover=(i == 5)); yy += item_h
        g.line(x + sc(12), yy + sep / 2, x + w - sc(12), yy + sep / 2, pal.text, 0.1); yy += sep
        def gsplitv(g, r): g.rrect(r, sc(2), None, outline=pal.text, ow=sc(1)); g.line((r[0] + r[2]) / 2, r[1], (r[0] + r[2]) / 2, r[3], pal.text, 1, sc(1))
        def gsplith(g, r): g.rrect(r, sc(2), None, outline=pal.text, ow=sc(1)); g.line(r[0], (r[1] + r[3]) / 2, r[2], (r[1] + r[3]) / 2, pal.text, 1, sc(1))
        def gwin(g, r): g.rrect(r, sc(2), None, outline=pal.text, ow=sc(1)); g.line(r[0], r[1] + sc(4), r[2], r[1] + sc(4), pal.text, 1, sc(1))
        def ggear(g, r):
            cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
            g.ellipse((cx - sc(6), cy - sc(6), cx + sc(6), cy + sc(6)), None, outline=pal.text, ow=sc(1.2)); g.ellipse((cx - sc(2.5), cy - sc(2.5), cx + sc(2.5), cy + sc(2.5)), None, outline=pal.text, ow=sc(1.1))
        def ginfo(g, r):
            cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
            g.ellipse((cx - sc(7), cy - sc(7), cx + sc(7), cy + sc(7)), None, outline=pal.text, ow=sc(1.1)); g.text_mid("i", r, sc(10), pal.text, align="c")
        row(yy, "Split pane side by side", "Alt+Shift+=", glyph=gsplitv); yy += item_h
        row(yy, "Split pane top and bottom", "Alt+Shift+-", glyph=gsplith); yy += item_h
        row(yy, "New window", "Ctrl+Shift+N", glyph=gwin); yy += item_h
        g.line(x + sc(12), yy + sep / 2, x + w - sc(12), yy + sep / 2, pal.text, 0.1); yy += sep
        row(yy, "Settings", "Ctrl+,", glyph=ggear); yy += item_h
        row(yy, "About", "", glyph=ginfo)
    return window(pal, 1180, 640, tabs, 0, body, menu=menu)

SETTINGS_NAV = ["Appearance", "Text & Parsi", "Profiles", "Interaction", "Keyboard", "About"]

def settings_page(pal, sel, rows, W=1180, H=760, overlay=None, preview_font="Vazirmatn"):
    tabs = [("Windows PowerShell", "powershell"), ("Settings", "settings")]
    def body(g, r):
        x0, y0, x1, y1 = r
        nav_w = sc(240)
        g.rect((x0, y0, x0 + nav_w, y1), pal.chrome)
        g.text("Settings", x0 + sc(24), y0 + sc(34), sc(20), pal.text, 1, UIB, "ls")
        yy = y0 + sc(58)
        for i, n in enumerate(SETTINGS_NAV):
            rr = (x0 + sc(8), yy, x0 + nav_w - sc(8), yy + sc(38))
            if i == sel:
                g.rrect(rr, sc(5), pal.text, 0.07)
                g.rrect((rr[0], rr[1] + sc(11), rr[0] + sc(3), rr[1] + sc(27)), sc(1.5), pal.accent)
            nav_icon(g, i, (rr[0] + sc(14), rr[1] + sc(11), rr[0] + sc(30), rr[1] + sc(27)), pal)
            g.text_mid(n, (rr[0] + sc(42), rr[1], rr[2], rr[3]), sc(13), pal.text)
            yy += sc(40)
        px = x0 + nav_w + sc(36); pw = (x1 - sc(36)) - px
        g.text(SETTINGS_NAV[sel], px, y0 + sc(48), sc(24), pal.text, 1, UIB, "ls")
        y = y0 + sc(72)
        for row in rows:
            y = row(g, px, y, pw)
        if overlay: overlay(g, r)
    return window(pal, W, H, tabs, 1, body)

def nav_icon(g, i, r, pal):
    cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2; t = pal.text
    if i == 0:
        g.ellipse((cx - sc(7), cy - sc(7), cx + sc(7), cy + sc(7)), None, outline=t, ow=sc(1.1))
        for a, (dx, dy) in enumerate(((-3, -2), (2, -3), (3.5, 1.5))):
            g.ellipse((cx + sc(dx) - sc(1.4), cy + sc(dy) - sc(1.4), cx + sc(dx) + sc(1.4), cy + sc(dy) + sc(1.4)), t)
    elif i == 1: g.text_mid("A", (r[0] - sc(2), r[1], cx + sc(2), r[3]), sc(13), t, path=UIB, align="c"); g.text_mid("پ", (cx, r[1] - sc(2), r[2] + sc(3), r[3]), sc(12), t, path=UIB, align="c", rtl=True)
    elif i == 2:
        g.ellipse((cx - sc(3.5), cy - sc(7), cx + sc(3.5), cy), None, outline=t, ow=sc(1.1)); g._blend(lambda d: d.arc([cx - sc(7), cy + sc(1), cx + sc(7), cy + sc(14)], 180, 360, fill=hx(t) + (255,), width=max(1, round(sc(1.1)))))
    elif i == 3:
        g.rrect((cx - sc(5), cy - sc(8), cx + sc(5), cy + sc(8)), sc(5), None, outline=t, ow=sc(1.1)); g.line(cx, cy - sc(8), cx, cy - sc(2), t, 1, sc(1.1))
    elif i == 4:
        g.rrect((cx - sc(8), cy - sc(5), cx + sc(8), cy + sc(5)), sc(1.5), None, outline=t, ow=sc(1.1))
        for k in range(4): g.rect((cx - sc(5.5) + k * sc(3.3), cy - sc(2.5), cx - sc(4) + k * sc(3.3), cy - sc(1)), t)
        g.line(cx - sc(4), cy + sc(2.3), cx + sc(4), cy + sc(2.3), t, 1, sc(1.1))
    else:
        g.ellipse((cx - sc(7), cy - sc(7), cx + sc(7), cy + sc(7)), None, outline=t, ow=sc(1.1)); g.text_mid("i", r, sc(10), t, align="c")

def row_base(g, pal, px, y, pw, title, desc, h=None):
    h = h or (sc(64) if desc else sc(52))
    g.rrect((px, y, px + pw, y + h), sc(5), pal.card)
    if desc:
        g.text(title, px + sc(18), y + h / 2 - sc(4), sc(13), pal.text, 1, UI, "ls")
        g.text(desc, px + sc(18), y + h / 2 + sc(14), sc(11.5), pal.text, 0.6, UI, "ls")
    else:
        g.text_mid(title, (px + sc(18), y, px + pw, y + h), sc(13), pal.text)
    return h

def row_choice(pal, title, desc, value):
    def f(g, px, y, pw):
        h = row_base(g, pal, px, y, pw, title, desc)
        bw = sc(230); b = (px + pw - bw - sc(16), y + h / 2 - sc(16), px + pw - sc(16), y + h / 2 + sc(16))
        g.rrect(b, sc(5), pal.text, 0.06, outline=pal.text, oa=0.12)
        g.text_mid(value, (b[0] + sc(12), b[1], b[2] - sc(30), b[3]), sc(12.5), pal.text, rtl=False)
        ic_down(g, b[2] - sc(16), (b[1] + b[3]) / 2, sc(8), pal.text, 0.8)
        return y + h + sc(4)
    return f
def row_toggle(pal, title, desc, on):
    def f(g, px, y, pw):
        h = row_base(g, pal, px, y, pw, title, desc)
        tw, th = sc(40), sc(20); t = (px + pw - tw - sc(20), y + h / 2 - th / 2, px + pw - sc(20), y + h / 2 + th / 2)
        g.text_mid("On" if on else "Off", (t[0] - sc(50), t[1], t[0] - sc(12), t[3]), sc(12.5), pal.text, 0.9, align="r")
        if on:
            g.rrect(t, th / 2, pal.accent); g.ellipse((t[2] - th / 2 - th * 0.3, t[1] + th / 2 - th * 0.3, t[2] - th / 2 + th * 0.3, t[1] + th / 2 + th * 0.3), 0xFFFFFF if pal.light else 0x000000)
        else:
            g.rrect(t, th / 2, None, outline=pal.text, oa=0.6); g.ellipse((t[0] + th / 2 - th * 0.25, t[1] + th / 2 - th * 0.25, t[0] + th / 2 + th * 0.25, t[1] + th / 2 + th * 0.25), pal.text, 0.8)
        return y + h + sc(4)
    return f
def row_stepper(pal, title, desc, value):
    def f(g, px, y, pw):
        h = row_base(g, pal, px, y, pw, title, desc)
        bw = sc(32); x2 = px + pw - sc(16)
        for k, sym in ((0, "+"), (2, "−")):
            b = (x2 - bw * (k + 1) - sc(70) * (k // 2), y + h / 2 - sc(16), x2 - bw * k - sc(70) * (k // 2), y + h / 2 + sc(16))
        bplus = (x2 - bw, y + h / 2 - sc(16), x2, y + h / 2 + sc(16))
        bmin = (x2 - bw * 2 - sc(76), bplus[1], x2 - bw - sc(76), bplus[3])
        for b, s in ((bplus, "+"), (bmin, "−")):
            g.rrect(b, sc(5), pal.text, 0.06, outline=pal.text, oa=0.12)
            mx_, my_ = (b[0] + b[2]) / 2, (b[1] + b[3]) / 2
            g.line(mx_ - sc(5), my_, mx_ + sc(5), my_, pal.text, 1, sc(1.1))
            if s == "+": g.line(mx_, my_ - sc(5), mx_, my_ + sc(5), pal.text, 1, sc(1.1))
        g.text_mid(value, (bmin[2], bmin[1], bplus[0], bplus[3]), sc(12.5), pal.text, align="c")
        return y + h + sc(4)
    return f
def row_buttons(pal, title, desc, btns):
    def f(g, px, y, pw):
        h = row_base(g, pal, px, y, pw, title, desc)
        x2 = px + pw - sc(16)
        for b in reversed(btns):
            w = g.tlen(b, sc(12.5)) + sc(28)
            r = (x2 - w, y + h / 2 - sc(16), x2, y + h / 2 + sc(16))
            g.rrect(r, sc(5), pal.text, 0.06, outline=pal.text, oa=0.12); g.text_mid(b, r, sc(12.5), pal.text, align="c")
            x2 -= w + sc(8)
        return y + h + sc(4)
    return f
def section(pal, label):
    def f(g, px, y, pw):
        g.text(label, px, y + sc(30), sc(14), pal.text, 1, UIB, "ls"); return y + sc(42)
    return f
def preview(pal, parsi="Vazirmatn"):
    def f(g, px, y, pw):
        y = section(pal, "Preview")(g, px, y, pw)
        h = sc(130)
        r = (px, y, px + pw, y + h)
        g.rrect(r, sc(6), pal.bg, outline=pal.text, oa=0.12)
        term = Term(pal, 12, parsi)
        L = [T("PS C:\\Users\\you> claude"),
             T(C("● سلام! من Claude هستم. چطور می‌تونم کمکت کنم؟", 14)),
             T(C("  ⎿ فایل main.rs با ۱۲۰ خط تغییر کرد ✓", 10)),
             T(C("  Codex: این تابع رو بازنویسی کردم (version 2.1)", 11)),
             T("  The quick brown fox → 0123456789 {}[]<>=!")]
        term.draw(g, r, L, pad=12)
        return y + h + sc(8)
    return f

def scene_settings_text(overlay=False, name="settings-parsi.png"):
    pal = Pal("Parsi Dark")
    rows = [
        row_choice(pal, "Terminal font", "Used for Latin text, symbols and the grid.", "Cascadia Mono"),
        row_stepper(pal, "Font size", "Also Ctrl+= / Ctrl+- / Ctrl+mouse wheel.", "12 pt"),
        row_choice(pal, "Font weight", "", "Normal"),
        section(pal, "Parsi"),
        row_choice(pal, "Parsi font", "Used to draw Parsi text with joined letters and correct order.", "Vazirmatn"),
        row_stepper(pal, "Parsi text size", "Relative to the terminal font size.", "100%"),
        row_toggle(pal, "Parsi shaping", "Join letters and order right-to-left words correctly.", True),
        row_buttons(pal, "Your fonts", "Add any .ttf or .otf file. It is copied into Parsi Terminal's fonts folder.", ["Add font…", "Open fonts folder"]),
        preview(pal),
    ]
    ov = font_picker(pal) if overlay else None
    return settings_page(pal, 1, rows, H=860, overlay=ov)

def font_picker(pal):
    def f(g, r):
        g.rect(r, (0, 0, 0), 0.35)
        W = sc(460); H = sc(470)
        x = (r[0] + r[2]) / 2 - W / 2 + sc(90); y = r[1] + sc(110)
        card = (x, y, x + W, y + H)
        shadow(g.im, card, sc(8), 0.6, sc(16))
        g.rrect(card, sc(8), pal.menu, outline=pal.text, oa=0.1)
        g.text("Parsi font", x + sc(20), y + sc(34), sc(16), pal.text, 1, UIB, "ls")
        sr = (x + sc(16), y + sc(50), x + W - sc(16), y + sc(84))
        g.rrect(sr, sc(5), pal.text, 0.06, outline=pal.text, oa=0.12)
        g.rect((sr[0] + sc(4), sr[3] - sc(2), sr[2] - sc(4), sr[3]), pal.accent)
        g.ellipse((sr[0] + sc(12), sr[1] + sc(10), sr[0] + sc(22), sr[1] + sc(20)), None, outline=pal.text, ow=sc(1.1))
        g.line(sr[0] + sc(21), sr[1] + sc(19), sr[0] + sc(25), sr[1] + sc(23), pal.text, 1, sc(1.1))
        g.text_mid("Type to search…", (sr[0] + sc(36), sr[1], sr[2], sr[3]), sc(13), pal.text, 0.45)
        items = [("Vazirmatn", ["Parsi"], True), ("Vazir Code", ["Parsi", "Mono"], False), ("Sahel", ["Parsi"], False),
                 ("Shabnam", ["Parsi"], False), ("Samim", ["Parsi"], False), ("IRANSansX", ["Parsi", "Added"], False),
                 ("Segoe UI", [], False), ("Tahoma", ["Parsi"], False)]
        yy = sr[3] + sc(8); ih = sc(40)
        for n, badges, chk in items:
            rr = (x + sc(8), yy, x + W - sc(8), yy + ih)
            if chk:
                g.rrect(rr, sc(5), pal.text, 0.07); g.rrect((rr[0] + sc(2), rr[1] + ih / 2 - sc(8), rr[0] + sc(5), rr[1] + ih / 2 + sc(8)), sc(1.5), pal.accent)
            g.text_mid(n, (rr[0] + sc(16), rr[1], rr[2], rr[3]), sc(13), pal.text)
            sample_path = PARSI.get(n)
            if sample_path:
                g.text_mid("پارسی", (rr[0] + sc(150), rr[1], rr[0] + sc(230), rr[3]), sc(14), pal.text, 0.75, path=sample_path, align="c", rtl=True)
            bx = rr[2] - sc(10)
            for b in reversed(badges):
                col = {"Parsi": 0x23D18B, "Added": pal.accent}.get(b, pal.text)
                w = g.tlen(b, sc(10.5)) + sc(14)
                br = (bx - w, rr[1] + ih / 2 - sc(10), bx, rr[1] + ih / 2 + sc(10))
                g.rrect(br, sc(10), col, 0.16); g.text_mid(b, br, sc(10.5), col if b != "Mono" else pal.text, align="c")
                bx -= w + sc(6)
            if chk:
                g.line(bx - sc(18), rr[1] + ih / 2, bx - sc(14), rr[1] + ih / 2 + sc(4), pal.accent, 1, sc(1.4)); g.line(bx - sc(14), rr[1] + ih / 2 + sc(4), bx - sc(6), rr[1] + ih / 2 - sc(5), pal.accent, 1, sc(1.4))
            yy += ih
    return f

def scene_settings_appearance():
    pal = Pal("Parsi Dark")
    rows = [
        row_choice(pal, "Color scheme", "Colors of the terminal and the window.", "Parsi Dark"),
        row_choice(pal, "Cursor shape", "Programs can still change it while running.", "Bar"),
        row_toggle(pal, "Blinking cursor", "", True),
        row_stepper(pal, "Padding", "Space around the text, in pixels.", "8"),
        row_choice(pal, "Text antialiasing", "", "Grayscale"),
    ]
    def swatches(g, px, y, pw):
        y = section(pal, "Color schemes")(g, px, y, pw)
        names = list(THEMES)
        cols = 3; gap = sc(10); w = (pw - gap * (cols - 1)) / cols; h = sc(62)
        for i, n in enumerate(names):
            p = Pal(n); cx = px + (i % cols) * (w + gap); cy = y + (i // cols) * (h + gap)
            r = (cx, cy, cx + w, cy + h)
            g.rrect(r, sc(6), p.bg, outline=pal.accent if n == "Parsi Dark" else pal.text, oa=1 if n == "Parsi Dark" else 0.15, ow=sc(2) if n == "Parsi Dark" else 1)
            g.text(n, cx + sc(12), cy + sc(24), sc(12), p.fg, 1, UI, "ls")
            for k in range(8):
                g.rrect((cx + sc(12) + k * sc(18), cy + sc(36), cx + sc(26) + k * sc(18), cy + sc(50)), sc(3), p.ansi[k + 8 if k else 8])
        return y + (len(names) + cols - 1) // cols * (h + gap)
    rows.append(swatches)
    return settings_page(pal, 0, rows, H=800)

def scene_settings_keyboard():
    pal = Pal("Parsi Dark")
    rows = [
        row_toggle(pal, "Full keyboard mode", "Send complete key events to the console. Best for Claude Code, Codex and other modern CLIs.", True),
        row_choice(pal, "Launch hotkey", "Opens Parsi Terminal from anywhere through its Start menu shortcut.", "Ctrl+Alt+T"),
        row_buttons(pal, "Start menu shortcut", "Creates or repairs the shortcut that carries the launch hotkey.", ["Apply"]),
        section(pal, "Shortcuts"),
    ]
    SH = [("New tab", "Ctrl+Shift+T"), ("Close tab or pane", "Ctrl+Shift+W"), ("Split side by side", "Alt+Shift+="), ("Split top and bottom", "Alt+Shift+-"),
          ("Move focus between panes", "Alt+Arrow keys"), ("Copy", "Ctrl+C (with selection) / Ctrl+Shift+C"), ("Paste", "Ctrl+V / Ctrl+Shift+V"),
          ("Settings", "Ctrl+,"), ("Full screen", "F11 / Alt+Enter")]
    for n, k in SH:
        def f(g, px, y, pw, n=n, k=k):
            r = (px, y, px + pw, y + sc(40)); g.rrect(r, sc(5), pal.card)
            g.text_mid(n, (r[0] + sc(16), r[1], r[2], r[3]), sc(13), pal.text)
            g.text_mid(k, (r[0], r[1], r[2] - sc(16), r[3]), sc(12.5), pal.text, 0.8, path=UIB, align="r")
            return y + sc(44)
        rows.append(f)
    return settings_page(pal, 4, rows, H=880)

def scene_light():
    pal = Pal("One Half Light")
    term = Term(pal, 11.5, "Shabnam")
    tabs = [("Codex", "custom"), ("PowerShell 7", "pwsh")]
    G_ = "#8A8F98"
    L = [
        T(C(">_ ", 6), C("OpenAI Codex", None, bold=True), C("  (research preview)", G_)),
        T(""),
        T(C("model: ", G_), "gpt-5-codex", C("   directory: ", G_), "~\\projects\\daftar"),
        T(""),
        T(C("user", 4, bold=True)),
        T("یک README پارسی کوتاه برای این پروژه بنویس"),
        T(""),
        T(C("codex", 5, bold=True)),
        T("فایل README.md ساخته شد. بخش‌ها:"),
        T(C("  • ", G_), "معرفی و هدف پروژه"),
        T(C("  • ", G_), "نصب و اجرا"),
        T(C("  • ", G_), "مثال: تبدیل «۱۴۰۵/۰۹/۲۰» به تاریخ میلادی"),
        T(""),
        T(C("✔ ", 2), C("Applied patch", 2), C(" README.md (+42 −0)", G_)),
        T(""),
        T(C("▌ ", 4), "متن را با فونت شبنم هم امتحان کن"),
        T(C("  ⏎ send   Shift+⏎ newline   Ctrl+C quit", G_)),
    ]
    def body(g, r): term.draw(g, r, L, cursor=(15, 34))
    return window(pal, 1100, 620, tabs, 0, body)

def scene_fonts():
    """Same Parsi line drawn with each bundled font (Parsi font setting)."""
    pal = Pal("Parsi Dark")
    W, H = sc(1000), sc(400)
    g = G(W, H, pal.bg + (255,))
    y = sc(26)
    for n, p in PARSI.items():
        g.text(n, sc(30), y + sc(22), sc(13), pal.accent, 1, MONO, "ls")
        g.text("ترمینال پارسی؛ ترمینالی که پارسی را درست نشان می‌دهد ۱۲۳۴", W - sc(30), y + sc(12), sc(22), pal.fg, 1, p, "rm", True)
        g.line(sc(30), y + sc(52), W - sc(30), y + sc(52), pal.text, 0.08)
        y += sc(72)
    return g.im

def main():
    os.makedirs(OUT, exist_ok=True)
    hero_win = scene_claude()
    save(hero_win, "claude-code.png")
    save(framed(hero_win, margin=48), "hero.png")
    save(scene_split(), "split-panes.png")
    save(scene_menu(), "new-tab-menu.png")
    save(scene_settings_text(), "settings-parsi.png")
    save(scene_settings_text(overlay=True), "font-picker.png")
    save(scene_settings_appearance(), "settings-appearance.png")
    save(scene_settings_keyboard(), "settings-keyboard.png")
    save(scene_light(), "light-theme.png")
    for nm, im in zip(("before", "after"), scene_compare()):
        save(im, "compare-%s.png" % nm)
    save(scene_fonts(), "parsi-fonts.png")
    # theme grid: the hero scene in four schemes
    tiles = [scene_claude(n, W=900, H=560) for n in ("Tokyo Night", "Catppuccin Mocha", "Dracula", "Nord")]
    tw, th = tiles[0].size; gap = int(sc(24))
    grid = gradient(tw * 2 + gap * 3, th * 2 + gap * 3, (32, 46, 110), (10, 14, 34))
    for i, t in enumerate(tiles):
        grid.alpha_composite(t, (gap + (i % 2) * (tw + gap), gap + (i // 2) * (th + gap)))
    save(grid, "themes.png")

if __name__ == "__main__":
    main()
