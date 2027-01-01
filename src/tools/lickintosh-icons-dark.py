import sys, os, colorsys
from PIL import Image

def lum(p):
    return 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]

def median(values):
    return sorted(values)[len(values) // 2]

def tile(img):
    w, h = img.size
    box = img.getchannel("A").point(lambda a: 255 if a > 200 else 0).getbbox() or (0, 0, w, h)
    x0, y0, x1, y1 = box
    bw, bh = x1 - x0, y1 - y0
    px = img.load()
    out = []
    for y in range(y0 + bh // 12, y1 - bh // 12):
        for x in range(x0 + bw // 12, x1 - bw // 12):
            edge = min(x - x0, x1 - 1 - x) < bw // 5 or min(y - y0, y1 - 1 - y) < bh // 5
            if edge and px[x, y][3] > 200:
                out.append(px[x, y])
    return out

def recolor(dark_path, clear_path):
    dark = Image.open(dark_path).convert("RGBA")
    ring = tile(dark)
    if not ring or median([lum(p) for p in ring]) < 80:
        return
    color = [median([p[i] for p in ring]) for i in range(3)]
    h, l, s = colorsys.rgb_to_hls(*(c / 255 for c in color))
    color = [round(c * 255) for c in colorsys.hls_to_rgb(h, min(max(l, 0.62), 0.78), s)]
    clear = Image.open(clear_path).convert("RGBA").resize(dark.size)
    cpx = clear.load()
    dpx = dark.load()
    out = Image.new("RGBA", dark.size)
    opx = out.load()
    for y in range(dark.height):
        f = y / max(dark.height - 1, 1)
        bg = (58 - 30 * f, 58 - 30 * f, 61 - 31 * f)
        for x in range(dark.width):
            c = cpx[x, y]
            v = lum(c) * c[3] / 255
            t = min(max((v - 70) / 130, 0), 1)
            k = 1.08 - 0.22 * f
            opx[x, y] = tuple(round(g * (1 - t) + min(h * k, 255) * t) for g, h in zip(bg, color)) + (dpx[x, y][3],)
    out.save(dark_path)

root = sys.argv[1]
for name in os.listdir(os.path.join(root, "dark")):
    clear = os.path.join(root, "clear-dark", name)
    if name.endswith(".png") and os.path.exists(clear):
        recolor(os.path.join(root, "dark", name), clear)
