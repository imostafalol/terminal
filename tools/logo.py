# Draws the Parsi Terminal "P" mark and writes icon files + logotype images.
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
import os
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A = lambda *p: os.path.join(ROOT, *p)
ACC = (96, 205, 255)

def lerp(a, b, t): return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))

def mark(size=1024, flat=False):
    S = 4096
    k = S / 1024
    # background gradient
    y, x = np.mgrid[0:S, 0:S].astype(np.float32) / S
    t = np.clip((x * 0.55 + y * 0.75) / 1.3, 0, 1)[..., None]
    c0 = np.array([36, 56, 140], np.float32); c1 = np.array([9, 14, 38], np.float32)
    bg = c0 * (1 - t) + c1 * t
    # cyan glow bottom-right
    d = np.sqrt((x - 0.78) ** 2 + (y - 0.82) ** 2)[..., None]
    glow = np.clip(1 - d / 0.55, 0, 1) ** 2 * 0.55
    bg = bg * (1 - glow) + np.array(ACC, np.float32) * 0.55 * glow
    img = Image.fromarray(bg.astype(np.uint8), "RGB").convert("RGBA")
    mask = Image.new("L", (S, S), 0)
    pad = 0 if flat else int(40 * k)
    ImageDraw.Draw(mask).rounded_rectangle((pad, pad, S - pad, S - pad), radius=int(230 * k), fill=255)
    # subtle inner highlight on top edge
    hl = Image.new("L", (S, S), 0)
    ImageDraw.Draw(hl).rounded_rectangle((pad, pad, S - pad, S - pad), radius=int(230 * k), outline=70, width=int(6 * k))
    hl = hl.filter(ImageFilter.GaussianBlur(4 * k))
    white = Image.new("RGBA", (S, S), (255, 255, 255, 255))
    img = Image.composite(white, img, hl.point(lambda v: v // 2))
    # the P
    pm = Image.new("L", (S, S), 0)
    d2 = ImageDraw.Draw(pm)
    L, T = 300 * k, 232 * k
    stem_w = 128 * k
    d2.rounded_rectangle((L, T, L + stem_w, 790 * k), radius=int(40 * k), fill=255)
    d2.rounded_rectangle((L, T, 730 * k, 612 * k), radius=int(190 * k), fill=255)
    d2.rectangle((L, T, L + 200 * k, 612 * k), fill=255)
    d2.rounded_rectangle((L + stem_w, T + 124 * k, 606 * k, 488 * k), radius=int(64 * k), fill=0)
    # restore stem (cutout overlaps nothing of stem)
    d2.rectangle((L + 40 * k, T + 124 * k, L + stem_w, 488 * k), fill=255)
    # soft shadow under P
    sh = pm.filter(ImageFilter.GaussianBlur(28 * k)).point(lambda v: int(v * 0.45))
    shadow = Image.new("RGBA", (S, S), (0, 0, 0, 255))
    off = Image.new("L", (S, S), 0); off.paste(sh, (0, int(18 * k)))
    img = Image.composite(shadow, img, off)
    img = Image.composite(white, img, pm)
    # cursor underscore
    cm = Image.new("L", (S, S), 0)
    ImageDraw.Draw(cm).rounded_rectangle((520 * k, 700 * k, 742 * k, 790 * k), radius=int(26 * k), fill=255)
    cglow = cm.filter(ImageFilter.GaussianBlur(40 * k)).point(lambda v: int(v * 0.6))
    img = Image.composite(Image.new("RGBA", (S, S), ACC + (255,)), img, cglow)
    img = Image.composite(Image.new("RGBA", (S, S), (150, 225, 255, 255)), img, cm)
    img.putalpha(mask)
    return img.resize((size, size), Image.LANCZOS)

def main():
    big = mark(1024)
    big.save(A("assets", "parsiterminal-1024.png"))
    big.resize((256, 256), Image.LANCZOS).save(A("assets", "parsiterminal-256.png"))
    big.resize((256, 256), Image.LANCZOS).save(A("assets", "parsiterminal.png"))
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    small = mark(1024, flat=True)  # fuller square for tiny sizes
    ims = [(small if s <= 32 else big).resize((s, s), Image.LANCZOS) for s in sizes]
    ims[-1].save(A("assets", "parsiterminal.ico"), sizes=[(s, s) for s in sizes], append_images=ims[:-1])
    big.resize((512, 512), Image.LANCZOS).save(A("docs", "img", "icon.png"))
    # logotype lockups
    fb = ImageFont.truetype(A("assets", "fonts", "Vazirmatn-Bold.ttf"), 150)
    fs = ImageFont.truetype(A("assets", "fonts", "Vazirmatn-Regular.ttf"), 52)
    for name, fg, sub in (("logotype-dark", (255, 255, 255), (160, 200, 235)), ("logotype-light", (14, 22, 52), (60, 90, 140))):
        W, H = 1400, 360
        im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        m = big.resize((300, 300), Image.LANCZOS)
        im.alpha_composite(m, (20, 30))
        d = ImageDraw.Draw(im)
        d.text((360, 40), "Parsi Terminal", font=fb, fill=fg)
        txt = "ترمینال پارسی"
        d.text((366, 236), txt, font=fs, fill=sub, direction="rtl")
        bb = im.getbbox(); im = im.crop((0, 0, bb[2] + 30, H))
        im.save(A("docs", "img", name + ".png"))

if __name__ == "__main__":
    main()
